---
title: Binary database dumps with PostgreSQL
weight: 3
---

- PostgreSQL's `pg_dump --format=c` creates a custom-format archive for restoration with `pg_restore`. See the [pg_dump flags](https://www.postgresql.org/docs/current/app-pgdump.html).
- Configure native flags in `Lifecycle::dumping_database` for application commands. The standalone factory below prepares a command without connecting to PostgreSQL:

```rust
# use spatie_backup::database::DbDumperFactory;
# let mut factory = DbDumperFactory::default();
factory.connections.insert("pgsql".into(), serde_json::json!({
    "driver": "pgsql",
    "dump": {"add_extra_option": "--format=c"} // and any other pg_dump flags
}));
# factory.connections.get_mut("pgsql").unwrap()["database"] = "database".into();
# factory.connections.get_mut("pgsql").unwrap()["username"] = "user".into();
# let command = factory.create_from_connection("pgsql")?.get_dump_command()?;
# assert!(command.args().iter().any(|arg| arg == "--format=c"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

- In a Laravel application, import connections with `DbDumperFactory::from_framework()` or configure the existing dumper in a lifecycle hook. Laravel's database config does not have a backup-specific `dump` field.
- Choose a dump extension that distinguishes the archive from a text SQL file:

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
config.backup.database_dump_file_extension = "backup".into(); // produces a FILENAME.backup database dump
# assert_eq!(config.backup.database_dump_file_extension, "backup");
```
