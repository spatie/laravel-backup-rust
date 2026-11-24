use spatie_backup::{
    BackupJob, Config, RunOptions, Storage, config::DumpFilenameBase, database::DbDumperFactory,
};
use spatie_laravel_standin::filesystem::LocalDisk;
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
        std::sync::Arc::new(|_| {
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
#[ignore = "requires the sqlite3 executable; run with --ignored"]
fn database_dump_is_filtered_compressed_archived_and_restorable() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.sqlite");
    sqlite(
        &source,
        "CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO users VALUES(3,'Alice'),(8,'literal; quote '' data'); CREATE TABLE secrets(value TEXT); INSERT INTO secrets VALUES('excluded'); CREATE TABLE sqlitex_data(value TEXT); INSERT INTO sqlitex_data VALUES('keep this table');",
    );
    for compressor in [None, Some("gzip"), Some("bzip2")] {
        let mut config = Config::default();
        config.backup.source.databases = vec!["sqlite".into()];
        config.backup.source.files.include.clear();
        config.backup.temporary_directory = root.path().join("temp");
        config.backup.database_dump_compressor = compressor.map(str::to_owned);
        config.backup.database_dump_filename_base = DumpFilenameBase::Connection;
        config.backup.database_dump_file_timestamp_format = Some("%Y-%m-%d".into());
        config.backup.verify_backup = true;
        config.backup.password = Some("restore secret".into());
        let mut factory = DbDumperFactory::default();
        factory.connections.insert("sqlite".into(), serde_json::json!({"driver": "sqlite", "database": source, "dump": {"exclude_tables": ["secrets"]}}));
        let mut storage = Storage::default();
        storage.add(
            "local",
            LocalDisk::new(root.path().join("disk"), None).unwrap(),
        );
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
        .unwrap();
        let bytes = storage
            .disk("local")
            .unwrap()
            .get(&format!("laravel-backup/{}", report.filename))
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
}
