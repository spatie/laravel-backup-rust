//! Native database dumps and restore checks using Laravel connection settings.

use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{
    BackupJob, Config, RunOptions, Storage, config::DumpFilenameBase, database::DbDumperFactory,
};
use std::{
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
};

fn sqlite(database: &std::path::Path, sql: &str) -> String {
    let mut child = Command::new("sqlite3")
        .arg(database)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("install sqlite3 for native tests");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(sql.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
#[test]
fn connection_urls_read_replicas_custom_drivers_and_dump_options_use_the_external_builder() {
    let mut factory = DbDumperFactory::default();
    factory.connections.insert(
        "mysql".into(),
        serde_json::json!({
            "driver": "pgsql", "database": "base", "username": "base-user",
            "url": "mysql://url-user:secret@url-host:3307/url-database?host=query-host",
            "read": {"host": ["read-host", "other"], "database": "read-database", "port": "3308"},
            "write": {"host": "write-host"},
            "dump": {"use_single_transaction": true, "skip_comments": false}
        }),
    );
    let dumper = factory.create_from_connection("mysql").unwrap();
    assert_eq!(dumper.database(), spatie_db_dumper::Database::MySql);
    assert_eq!(dumper.get_host(), "read-host");
    assert_eq!(dumper.get_db_name(), "read-database");
    let command = dumper.get_dump_command().unwrap();
    assert!(
        command
            .args()
            .iter()
            .any(|arg| arg == "--single-transaction")
    );
    factory.connections.insert(
        "url".into(),
        serde_json::json!("postgres://user:secret@host/database"),
    );
    assert_eq!(
        factory.create_from_connection("url").unwrap().get_db_name(),
        "database"
    );
    factory.extend(
        "custom",
        Box::new(|_| {
            Ok(spatie_db_dumper::DbDumper::new(
                spatie_db_dumper::Database::MySql,
            ))
        }),
    );
    factory.connections.insert(
        "custom".into(),
        serde_json::json!({"driver":"custom", "database":"custom-db", "username":"custom-user"}),
    );
    assert_eq!(
        factory
            .create_from_connection("custom")
            .unwrap()
            .get_db_name(),
        "custom-db"
    );
    factory.connections.insert(
        "bad".into(),
        serde_json::json!({"driver":"mysql", "dump":{"typo_option":false}}),
    );
    assert!(factory.create_from_connection("bad").is_err());
}
#[test]
fn false_dump_flags_are_skipped_but_false_setter_values_are_applied() {
    let mut factory = DbDumperFactory::default();
    factory.extend(
        "mysql",
        Box::new(|_| {
            Ok(
                spatie_db_dumper::DbDumper::new(spatie_db_dumper::Database::MySql)
                    .set_skip_ssl(true),
            )
        }),
    );
    factory.connections.insert(
        "mysql".into(),
        serde_json::json!({
            "driver": "mysql", "database": "app", "username": "backup",
            "dump": {
                "do_not_create_tables": false,
                "do_not_dump_data": false,
                "skip_comments": false,
                "setSkipSsl": false
            }
        }),
    );
    let command = factory
        .create_from_connection("mysql")
        .unwrap()
        .get_dump_command()
        .unwrap();
    assert!(
        !command
            .args()
            .iter()
            .any(|arg| arg == "--no-create-info" || arg == "--no-data")
    );
    assert!(command.args().iter().any(|arg| arg == "--skip-comments"));
    let credentials = command.args()[0]
        .to_str()
        .unwrap()
        .strip_prefix("--defaults-extra-file=")
        .unwrap();
    assert!(
        !fs::read_to_string(credentials)
            .unwrap()
            .contains("ssl-mode=DISABLED")
    );

    for options in [
        serde_json::json!({"do_not_create_tables": true, "do_not_dump_data": true}),
        serde_json::json!({"do_not_create_tables": null, "do_not_dump_data": null}),
        serde_json::json!(["do_not_create_tables", "do_not_dump_data"]),
    ] {
        factory.connections.get_mut("mysql").unwrap()["dump"] = options;
        let command = factory
            .create_from_connection("mysql")
            .unwrap()
            .get_dump_command()
            .unwrap();
        assert!(command.args().iter().any(|arg| arg == "--no-create-info"));
        assert!(command.args().iter().any(|arg| arg == "--no-data"));
        let credentials = command.args()[0]
            .to_str()
            .unwrap()
            .strip_prefix("--defaults-extra-file=")
            .unwrap();
        assert!(
            fs::read_to_string(credentials)
                .unwrap()
                .contains("ssl-mode=DISABLED")
        );
    }
}

#[tokio::test]
async fn database_dump_is_filtered_compressed_archived_and_restorable() {
    let root = tempfile::tempdir().unwrap();
    let temporary = root.path().join("temp");
    fs::create_dir(&temporary).unwrap();
    #[cfg(unix)]
    let temporary = {
        let alias = root.path().join("temp-alias");
        std::os::unix::fs::symlink(&temporary, &alias).unwrap();
        alias
    };
    let base = root.path().to_owned();
    let app = laravel::Application::configure()
        .for_testing(root.path())
        .with_config(move |config, _| {
            config.app.base_path = base;
            config.database.default = "sqlite".into();
            config.database.add_connection(
                "sqlite",
                ConnectionConfig::new("sqlite://source.sqlite?mode=rwc"),
            );
        })
        .create();
    app.scope(async || {
    let connection = laravel::db::connection("sqlite").unwrap();
    connection.query("CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO users VALUES(3,'Alice'),(8,'literal; quote '' data'); CREATE TABLE secrets(value TEXT); INSERT INTO secrets VALUES('excluded'); CREATE TABLE sqlitex_data(value TEXT); INSERT INTO sqlitex_data VALUES('keep this table');")
        .unprepared().await.unwrap();
    for compressor in [None, Some("gzip"), Some("bzip2")] {
        let mut config = Config::default();
        config.backup.source.databases = Some(vec!["sqlite".into()]);
        config.backup.source.files.include.clear();
        config.backup.temporary_directory = temporary.clone();
        config.backup.database_dump_compressor = compressor.map(str::to_owned);
        config.backup.database_dump_filename_base = DumpFilenameBase::Connection;
        config.backup.database_dump_file_timestamp_format = Some("%Y-%m-%d".into());
        config.backup.verify_backup = true;
        config.backup.password = Some("restore secret".into());
        let mut factory = DbDumperFactory::from_framework().unwrap();
        factory.connections.get_mut("sqlite").unwrap()["dump"] = serde_json::json!({"exclude_tables": ["secrets"]});
        let mut storage = Storage::default();
        storage.add(
            "local",
            LocalDisk::new(root.path().join("disk")),
        ).unwrap();
        let now = "2026-11-23T12:00:00Z".parse().unwrap();
        let report = BackupJob {
            config: &config,
            storage: &mut storage,
            lifecycle: &(),
            options: RunOptions {
                only_db: true,
                ..Default::default()
            },
            dumpers: &factory,
        }
        .run(now)
        .await
        .unwrap();
        let bytes = storage
            .disk("local")
            .unwrap()
            .get(&format!("laravel-backup/{}", report.filename))
            .await
            .unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(zip.len(), 1);
        let ext = match compressor {
            Some("gzip") => ".gz",
            Some("bzip2") => ".bz2",
            _ => "",
        };
        let mut dump = Vec::new();
        zip.by_name_decrypt(
            &format!("db-dumps/sqlite-sqlite-2026-11-23.sql{ext}"),
            b"restore secret",
        )
        .unwrap()
        .read_to_end(&mut dump)
        .unwrap();
        let sql = if let Some(compressor) = compressor {
            let path = root.path().join("dump.compressed");
            fs::write(&path, dump).unwrap();
            let output = Command::new(compressor)
                .arg("-dc")
                .arg(path)
                .output()
                .unwrap();
            assert!(output.status.success());
            String::from_utf8(output.stdout).unwrap()
        } else {
            String::from_utf8(dump).unwrap()
        };
        let restored = root.path().join(format!("restore{ext}.sqlite"));
        sqlite(&restored, &sql);
        assert_eq!(
            sqlite(&restored, "SELECT id,name FROM users ORDER BY id;"),
            "3|Alice\n8|literal; quote ' data\n"
        );
        assert_eq!(
            sqlite(&restored, "SELECT value FROM sqlitex_data;"),
            "keep this table\n"
        );
        assert_eq!(
            sqlite(
                &restored,
                "SELECT count(*) FROM sqlite_master WHERE name='secrets';"
            ),
            "0\n"
        );
    }
    connection.close().await;
    }).await;
}

#[cfg(feature = "database-sqlite")]
#[tokio::test]
async fn framework_connection_options_preserve_sqlite_paths_readers_writers_and_mariadb() {
    use laravel::config::database::Endpoint;
    let root = tempfile::tempdir().unwrap();
    let base = root.path().to_owned();
    let app = laravel::Application::configure()
        .for_testing(root.path())
        .with_config(move |config, _| {
            config.app.base_path = base;
            config.database.add_connection(
                "typed",
                ConnectionConfig::sqlite(
                    laravel::config::database::SqliteOptions::new().filename("typed.sqlite"),
                ),
            );
            config
                .database
                .add_connection("memory", ConnectionConfig::new("sqlite::memory:"));
            config.database.add_connection(
                "encoded",
                ConnectionConfig::new("sqlite://data%20with%20spaces.sqlite?mode=rwc"),
            );
            config.database.add_connection(
                "named-memory",
                ConnectionConfig::new("sqlite://named.sqlite?mode=memory&cache=shared"),
            );
            config.database.add_connection(
                "typed-memory",
                ConnectionConfig::sqlite(laravel::config::database::SqliteOptions::new()),
            );
            config.database.add_connection(
                "reader",
                ConnectionConfig::new("postgres://user@primary:5432/app")
                    .read(Endpoint::hosts(["reader:5433", "other:5434"]))
                    .write(Endpoint::new("postgres://writer@writer-host/other")),
            );
            config.database.add_connection(
                "writer",
                ConnectionConfig::new("postgres://user@primary/app")
                    .write(Endpoint::new("postgres://writer@writer-host/other")),
            );
            #[cfg(feature = "database-mysql")]
            config.database.add_connection(
                "mariadb",
                ConnectionConfig::mariadb(
                    laravel::config::database::MySqlOptions::new()
                        .host("maria-host")
                        .database("maria-db")
                        .username("user"),
                ),
            );
            #[cfg(feature = "database-postgres")]
            config.database.add_connection(
                "typed-postgres",
                ConnectionConfig::postgres(
                    laravel::config::database::PostgresOptions::new()
                        .host("primary")
                        .database("database/with spaces")
                        .username("user@name")
                        .password("p@ss:word"),
                )
                .read(Endpoint::hosts(["reader:5433"])),
            );
        })
        .create();
    app.scope(async || {
        let factory = DbDumperFactory::from_framework().unwrap();
        assert_eq!(
            factory
                .create_from_connection("typed")
                .unwrap()
                .get_db_name(),
            root.path().join("typed.sqlite").to_str().unwrap()
        );
        assert_eq!(
            factory
                .create_from_connection("encoded")
                .unwrap()
                .get_db_name(),
            root.path()
                .join("data with spaces.sqlite")
                .to_str()
                .unwrap()
        );
        for name in ["memory", "named-memory", "typed-memory"] {
            assert!(
                factory
                    .create_from_connection(name)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("file-backed SQLite")
            );
        }
        let reader = factory.create_from_connection("reader").unwrap();
        assert_eq!(reader.get_host(), "reader");
        assert_eq!(reader.get_db_name(), "app");
        assert!(
            reader
                .get_dump_command()
                .unwrap()
                .args()
                .iter()
                .any(|arg| arg == "5433")
        );
        let writer = factory.create_from_connection("writer").unwrap();
        assert_eq!(writer.get_host(), "writer-host");
        assert_eq!(writer.get_db_name(), "other");
        #[cfg(feature = "database-postgres")]
        {
            let postgres = factory.create_from_connection("typed-postgres").unwrap();
            assert_eq!(postgres.get_host(), "reader");
            assert_eq!(postgres.get_db_name(), "database/with spaces");
            assert_eq!(factory.connections["typed-postgres"]["port"], 5433);
            assert_eq!(
                factory.connections["typed-postgres"]["username"],
                "user@name"
            );
            assert_eq!(
                factory.connections["typed-postgres"]["password"],
                "p@ss:word"
            );
        }
        #[cfg(feature = "database-mysql")]
        assert_eq!(
            factory
                .create_from_connection("mariadb")
                .unwrap()
                .database(),
            spatie_db_dumper::Database::MariaDb
        );
    })
    .await;

    for source in [
        ConnectionConfig::new("sqlite://relative.sqlite"),
        ConnectionConfig::sqlite(
            laravel::config::database::SqliteOptions::new().filename("relative.sqlite"),
        ),
    ] {
        let app = laravel::Application::configure()
            .for_testing(root.path())
            .with_config(move |config, _| {
                config.database.add_connection(
                    "invalid-sqlite-reader",
                    source.read(Endpoint::hosts(["some-host"])),
                );
            })
            .create();
        app.scope(async || {
            assert!(
                DbDumperFactory::from_framework()
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("SQLite does not support host overrides")
            );
        })
        .await;
    }
}
