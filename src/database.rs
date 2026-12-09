use crate::{
    Result,
    backup::Lifecycle,
    config::{BackupConfig, DumpFilenameBase},
    invalid, logical_path,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use spatie_db_dumper::{Bzip2Compressor, Database, DbDumper, GzipCompressor};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Creates a dumper for a registered driver from its connection configuration.
pub type DumperFactory = Box<dyn Fn(&Value) -> Result<DbDumper> + Send + Sync>;
/// Adds an application-defined compressor to a native dumper.
pub type CompressorFactory = Box<dyn Fn(DbDumper) -> DbDumper + Send + Sync>;
/// Native dumpers backed by named Laravel database connections.
#[derive(Default)]
pub struct DbDumperFactory {
    /// Imported connection settings or explicit connection objects/URLs.
    pub connections: BTreeMap<String, Value>,
    /// Factories keyed by lowercase driver name. Prefer [`Self::extend`] for registration.
    pub custom: BTreeMap<String, DumperFactory>,
    /// Factories keyed by the configured dump compressor name.
    pub compressors: BTreeMap<String, CompressorFactory>,
}
impl std::fmt::Debug for DbDumperFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbDumperFactory")
            .field("connections", &self.connections.keys())
            .field("custom", &self.custom.keys())
            .field("compressors", &self.compressors.keys())
            .finish()
    }
}
impl DbDumperFactory {
    /// Import the application's actual database manager configuration, without opening pools.
    pub fn from_framework() -> Result<Self> {
        use laravel::config::database::{Host, Source};

        let mut factory = Self::default();
        let manager = laravel::db::manager();
        for name in manager.connection_names() {
            let connection = manager.configuration(&name)?;
            // A dump uses the first reader, or the writer when no read endpoint is configured.
            let endpoint = connection
                .read
                .as_ref()
                .or(connection.write.as_ref())
                .and_then(|endpoint| endpoint.hosts.first());
            let source = match endpoint {
                Some(Host::Url(url)) => Source::Url(url.clone()),
                _ => connection.source.clone(),
            };
            let mut value = match &source {
                Source::Url(url) => {
                    #[cfg(feature = "database-sqlite")]
                    if url.starts_with("sqlite:") {
                        if endpoint.is_some_and(|host| matches!(host, Host::Address(_))) {
                            return Err(invalid("SQLite does not support host overrides"));
                        }
                        factory
                            .connections
                            .insert(name, sqlite_url_connection(url)?);
                        continue;
                    }
                    json!({"url": url})
                }
                #[cfg(feature = "database-sqlite")]
                Source::Sqlite(options) => {
                    if endpoint.is_some_and(|host| matches!(host, Host::Address(_))) {
                        return Err(invalid("SQLite does not support host overrides"));
                    }
                    factory.connections.insert(name, sqlite_connection(options));
                    continue;
                }
                #[cfg(feature = "database-postgres")]
                Source::Postgres(options) => json!({
                    "driver": "postgres", "host": options.host, "port": options.port,
                    "database": options.database, "username": options.username,
                    "password": options.password, "unix_socket": options.socket,
                }),
                #[cfg(feature = "database-mysql")]
                Source::MySql(options) | Source::MariaDb(options) => json!({
                    "driver": if matches!(source, Source::MariaDb(_)) { "mariadb" } else { "mysql" },
                    "host": options.host, "port": options.port, "database": options.database,
                    "username": options.username, "password": options.password,
                    "unix_socket": options.socket, "charset": options.charset,
                }),
                _ => {
                    return Err(invalid(format!(
                        "unsupported typed database source for `{name}`; enable its database feature or use a URL"
                    )));
                }
            };
            if let Some(Host::Address(address)) = endpoint {
                if value["url"]
                    .as_str()
                    .is_some_and(|url| url.starts_with("sqlite:"))
                {
                    return Err(invalid("SQLite does not support host overrides"));
                }
                let endpoint = url::Url::parse(&format!("tcp://{address}"))
                    .map_err(|_| invalid("invalid read host"))?;
                let host = endpoint
                    .host_str()
                    .ok_or_else(|| invalid("invalid read host"))?;
                if let Some(source) = value["url"].as_str() {
                    let mut url =
                        url::Url::parse(source).map_err(|_| invalid("invalid database URL"))?;
                    url.set_host(Some(host))
                        .map_err(|_| invalid("invalid read host"))?;
                    if let Some(port) = endpoint.port() {
                        url.set_port(Some(port))
                            .map_err(|_| invalid("invalid read port"))?;
                    }
                    value["url"] = json!(url.as_str());
                } else {
                    value["host"] = json!(host);
                    if let Some(port) = endpoint.port() {
                        value["port"] = json!(port);
                    }
                }
            }
            factory.connections.insert(name, value);
        }
        Ok(factory)
    }

    /// Register a driver factory, normalizing the driver name to lowercase.
    pub fn extend(&mut self, driver: impl Into<String>, factory: DumperFactory) {
        self.custom
            .insert(driver.into().to_ascii_lowercase(), factory);
    }
    /// Create a native dumper, applying read-endpoint overrides and dump options.
    pub fn create_from_connection(&self, name: &str) -> Result<DbDumper> {
        let config = self
            .connections
            .get(name)
            .ok_or_else(|| invalid(format!("database connection `{name}` is not configured")))?;
        let mut config = if let Some(url) = config.as_str() {
            serde_json::Map::from_iter([("url".into(), Value::String(url.into()))])
        } else {
            config
                .as_object()
                .cloned()
                .ok_or_else(|| invalid("database connection must be an object or URL"))?
        };
        let read = config.remove("read");
        // Read replicas override the base connection, never the write connection.
        if let Some(read) = &read {
            config.extend(
                read.as_object()
                    .ok_or_else(|| invalid("read connection must be an object"))?
                    .clone(),
            );
        }
        let driver = read
            .as_ref()
            .and_then(|r| r.get("driver"))
            .and_then(Value::as_str)
            .or_else(|| {
                config
                    .get("url")
                    .and_then(Value::as_str)
                    .and_then(|url| url.split_once(':').map(|pair| pair.0))
            })
            .or_else(|| config.get("driver").and_then(Value::as_str))
            .ok_or_else(|| invalid("database driver is missing"))?
            .to_ascii_lowercase();
        let mut dumper = if let Some(factory) = self.custom.get(&driver) {
            factory(&Value::Object(config.clone()))?
        } else {
            DbDumper::new(match driver.as_str() {
                "mysql" => Database::MySql,
                "mariadb" => Database::MariaDb,
                "pgsql" | "postgres" | "postgresql" => Database::PostgreSql,
                "sqlite" | "sqlite3" => Database::Sqlite,
                "mongodb" | "mongodb+srv" => Database::MongoDb,
                other => {
                    return Err(invalid(format!("unsupported database driver `{other}`")));
                }
            })
        };
        let text = |key: &str| -> Result<Option<&str>> {
            config
                .get(key)
                .filter(|v| !v.is_null())
                .map(|v| {
                    v.as_str()
                        .ok_or_else(|| invalid(format!("connection `{key}` must be a string")))
                })
                .transpose()
        };
        if let Some(name) = text("database")? {
            dumper = dumper.set_db_name(name);
        }
        if let Some(user) = text("username")? {
            dumper = dumper.set_user_name(user);
        }
        if let Some(password) = text("password")? {
            dumper = dumper.set_password(password);
        }
        if let Some(host) = config.get("host") {
            let host = host.as_array().and_then(|v| v.first()).unwrap_or(host);
            dumper = dumper.set_host(host.as_str().ok_or_else(|| {
                invalid("connection host must be a string or non-empty string array")
            })?);
        }
        if let Some(port) = config.get("port").filter(|v| !v.is_null()) {
            dumper = dumper.set_port(
                port.as_u64()
                    .or_else(|| port.as_str()?.parse().ok())
                    .and_then(|n| u16::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| invalid("port must be between 1 and 65535"))?,
            );
        }
        if let Some(url) = text("url")? {
            dumper = dumper.set_database_url(url)?;
            if let Some(read) = read.as_ref().and_then(Value::as_object) {
                for key in ["database", "username", "password", "host", "port"] {
                    if let Some(value) = read.get(key).filter(|v| !v.is_null()) {
                        let value = if key == "host" {
                            value.as_array().and_then(|v| v.first()).unwrap_or(value)
                        } else {
                            value
                        };
                        dumper = apply_option(dumper, key, value)?;
                    }
                }
            }
        }
        if let Some(database) = text("connect_via_database")? {
            dumper = dumper.set_db_name(database);
        }
        if let Some(charset) = text("charset")? {
            dumper = dumper.set_default_character_set(charset);
        }
        if let Some(socket) = text("unix_socket")? {
            dumper = dumper.set_socket(socket);
        }
        if let Some(options) = config.get("dump") {
            match options {
                Value::Array(options) => {
                    for option in options {
                        dumper = apply_option(
                            dumper,
                            option
                                .as_str()
                                .ok_or_else(|| invalid("dump option list must contain strings"))?,
                            &Value::Null,
                        )?;
                    }
                }
                Value::Object(options) => {
                    for (name, value) in options {
                        dumper = apply_option(dumper, name, value)?;
                    }
                }
                _ => return Err(invalid("dump options must be an object or array")),
            }
        }
        if dumper.database() == Database::Sqlite && dumper.get_db_name() == ":memory:" {
            return Err(invalid(
                "native backups require a file-backed SQLite database; an external sqlite3 process cannot read the application's in-memory database",
            ));
        }
        Ok(dumper)
    }
    /// Dump selected connections into `db-dumps`, rejecting filename collisions.
    pub async fn dump(
        &self,
        config: &BackupConfig,
        allowed: &[String],
        directory: &Path,
        now: DateTime<Utc>,
        timeout: Option<Duration>,
        lifecycle: &dyn Lifecycle,
    ) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        let mut names = HashSet::new();
        let started = Instant::now();
        let databases = config
            .source
            .databases
            .clone()
            .unwrap_or_else(|| vec![laravel::config().database.default.clone()]);
        for name in &databases {
            if !allowed.is_empty() && !allowed.contains(name) {
                continue;
            }
            let mut dumper = self.create_from_connection(name)?;
            if let Some(timeout) = timeout {
                let remaining = timeout
                    .checked_sub(started.elapsed())
                    .filter(|d| !d.is_zero())
                    .ok_or(crate::Error::Timeout)?;
                dumper = dumper.set_timeout(remaining);
            }
            if let Some(compressor) = &config.database_dump_compressor {
                dumper = match compressor.as_str() {
                    "gzip" => dumper.use_compressor(GzipCompressor),
                    "bzip2" => dumper.use_compressor(Bzip2Compressor),
                    other => self
                        .compressors
                        .get(other)
                        .ok_or_else(|| invalid(format!("unknown compressor `{other}`")))?(
                        dumper
                    ),
                };
            }
            lifecycle.dumping_database(name, &mut dumper)?;
            lifecycle
                .event(
                    "DumpingDatabase",
                    json!({"connection": name, "database": dumper.get_db_name()}),
                )
                .await?;
            let kind = match dumper.database() {
                Database::MySql => "mysql",
                Database::MariaDb => "mariadb",
                Database::PostgreSql => "postgresql",
                Database::Sqlite => "sqlite",
                Database::MongoDb => "mongodb",
            };
            let base = match config.database_dump_filename_base {
                DumpFilenameBase::Connection => name.clone(),
                DumpFilenameBase::Database if dumper.database() == Database::Sqlite => {
                    format!("{name}-database")
                }
                DumpFilenameBase::Database => dumper.get_db_name().into(),
            };
            let timestamp = match &config.database_dump_file_timestamp_format {
                Some(format) => {
                    let timezone: chrono_tz::Tz = config
                        .timezone
                        .parse()
                        .map_err(|_| invalid("invalid timezone"))?;
                    if chrono::format::StrftimeItems::new(format)
                        .any(|item| matches!(item, chrono::format::Item::Error))
                    {
                        return Err(invalid("invalid dump timestamp format"));
                    }
                    format!("-{}", now.with_timezone(&timezone).format(format))
                }
                None => String::new(),
            };
            let extension = if config.database_dump_file_extension.is_empty() {
                if dumper.database() == Database::MongoDb {
                    "archive"
                } else {
                    "sql"
                }
            } else {
                &config.database_dump_file_extension
            };
            let compression = dumper.get_compressor_extension();
            let filename = format!(
                "{kind}-{base}{timestamp}.{extension}{}",
                if compression.is_empty() {
                    String::new()
                } else {
                    format!(".{compression}")
                }
            );
            logical_path(&filename)?;
            if filename.contains('/') {
                return Err(invalid("database dump filename cannot contain directories"));
            }
            if !names.insert(filename.clone()) {
                return Err(invalid(
                    "database dumps would overwrite one another; use connection filename base",
                ));
            }
            let path = directory.join("db-dumps").join(filename);
            std::fs::create_dir_all(path.parent().ok_or_else(|| invalid("invalid dump path"))?)?;
            let output = path.clone();
            tokio::task::spawn_blocking(move || dumper.dump_to_file(output)).await??;
            paths.push(path);
        }
        Ok(paths)
    }
}
#[cfg(feature = "database-sqlite")]
fn sqlite_connection(options: &laravel::config::database::SqliteOptions) -> Value {
    let path = if options.in_memory {
        PathBuf::from(":memory:")
    } else {
        laravel::config().app.base_path.join(&options.filename)
    };
    json!({"driver": "sqlite", "database": path})
}
#[cfg(feature = "database-sqlite")]
fn sqlite_url_connection(source: &str) -> Result<Value> {
    let rest = source
        .strip_prefix("sqlite:")
        .ok_or_else(|| invalid("invalid SQLite URL"))?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.strip_prefix("//").unwrap_or(path);
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .map_err(|_| invalid("invalid UTF-8 in SQLite filename"))?;
    let mut options = laravel::config::database::SqliteOptions::new();
    if !path.is_empty() {
        options = options.filename(path.as_ref());
    }
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == "mode" {
            match value.as_ref() {
                "memory" => options = options.in_memory(true),
                "ro" => options.in_memory = false,
                "rw" | "rwc" => {}
                _ => return Err(invalid("invalid SQLite mode")),
            }
        }
    }
    Ok(sqlite_connection(&options))
}
fn strings(value: &Value) -> Result<Vec<String>> {
    if let Some(value) = value.as_str() {
        return Ok(value.split(',').map(|s| s.trim().to_owned()).collect());
    }
    value
        .as_array()
        .ok_or_else(|| invalid("expected a string or array"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("expected an array of strings"))
        })
        .collect()
}
fn apply_option(mut dumper: DbDumper, name: &str, value: &Value) -> Result<DbDumper> {
    let normalized = name
        .chars()
        .filter(|c| *c != '_' && *c != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    let key = normalized.strip_prefix("set").unwrap_or(&normalized);
    let string = || {
        value
            .as_str()
            .ok_or_else(|| invalid(format!("dump option `{name}` requires a string")))
    };
    let enabled = value.is_null() || value.as_bool() == Some(true);
    dumper = match key {
        "database" | "dbname" => dumper.set_db_name(string()?),
        "username" => dumper.set_user_name(string()?),
        "password" => dumper.set_password(string()?),
        "host" => dumper.set_host(string()?),
        "port" => dumper.set_port(
            value
                .as_u64()
                .or_else(|| value.as_str()?.parse().ok())
                .and_then(|n| u16::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or_else(|| invalid("port must be between 1 and 65535"))?,
        ),
        "databaseurl" => dumper.set_database_url(string()?)?,
        "dumpbinarypath" => dumper.set_dump_binary_path(string()?),
        "timeout" => dumper.set_timeout(Duration::from_secs(
            value
                .as_u64()
                .ok_or_else(|| invalid("dump timeout must be an unsigned integer"))?,
        )),
        "includetables" => dumper.include_tables(strings(value)?),
        "excludetables" => dumper.exclude_tables(strings(value)?),
        "excludetablesdata" => dumper.exclude_tables_data(strings(value)?),
        "addextraoption" | "addextraoptionafterdbname" => {
            for option in if value.is_array() {
                strings(value)?
            } else {
                vec![string()?.into()]
            } {
                dumper = if key == "addextraoption" {
                    dumper.add_extra_option(option)
                } else {
                    dumper.add_extra_option_after_db_name(option)
                };
            }
            dumper
        }
        "skipssl" => dumper.set_skip_ssl(
            value
                .as_bool()
                .ok_or_else(|| invalid("skip_ssl must be a boolean"))?,
        ),
        "sslflag" => dumper.set_ssl_flag(string()?),
        "defaultcharacterset" => dumper.set_default_character_set(string()?),
        "gtidpurged" | "mysqlgtidpurged" => dumper.set_gtid_purged(string()?),
        "authenticationdatabase" | "mongodbuserauth" => {
            dumper.set_authentication_database(string()?)
        }
        "collection" => dumper.set_collection(string()?),
        "socket" => dumper.set_socket(string()?),
        "usesingletransaction" if enabled => dumper.use_single_transaction(),
        "donotusesingletransaction" if enabled => dumper.do_not_use_single_transaction(),
        "skipcomments" if enabled => dumper.skip_comments(),
        "donotskipcomments" if enabled => dumper.do_not_skip_comments(),
        "useextendedinserts" if enabled => dumper.use_extended_inserts(),
        "donotuseextendedinserts" if enabled => dumper.do_not_use_extended_inserts(),
        "skiplocktables" if enabled => dumper.skip_lock_tables(),
        "donotskiplocktables" if enabled => dumper.do_not_skip_lock_tables(),
        "usequick" if enabled => dumper.use_quick(),
        "donotusequick" if enabled => dumper.do_not_use_quick(),
        "donotusecolumnstatistics" if enabled => dumper.do_not_use_column_statistics(),
        "skipautoincrement" if enabled => dumper.skip_auto_increment(),
        "donotskipautoincrement" if enabled => dumper.do_not_skip_auto_increment(),
        "includeroutines" if enabled => dumper.include_routines(),
        "withoutsandboxmode" if enabled => dumper.without_sandbox_mode(),
        "useinserts" if enabled => dumper.use_inserts(),
        "donotcreatetables" if enabled => dumper.do_not_create_tables(),
        "donotdumpdata" if enabled => dumper.do_not_dump_data(),
        "useappendmode" if enabled => dumper.use_append_mode(),
        "usesingletransaction"
        | "donotusesingletransaction"
        | "skipcomments"
        | "donotskipcomments"
        | "useextendedinserts"
        | "donotuseextendedinserts"
        | "skiplocktables"
        | "donotskiplocktables"
        | "usequick"
        | "donotusequick"
        | "donotusecolumnstatistics"
        | "skipautoincrement"
        | "donotskipautoincrement"
        | "includeroutines"
        | "withoutsandboxmode"
        | "useinserts"
        | "donotcreatetables"
        | "donotdumpdata"
        | "useappendmode"
            if value.as_bool() == Some(false) =>
        {
            return Ok(dumper);
        }
        _ => return Err(invalid(format!("unknown or invalid dump option `{name}`"))),
    };
    Ok(dumper)
}
