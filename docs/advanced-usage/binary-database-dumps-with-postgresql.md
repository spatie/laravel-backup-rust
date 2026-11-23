---
title: Binary database dumps with PostgreSQL
weight: 3
---

PostgreSQL has the ability to produce binary database dumps via the `pg_dump` command, which produce smaller files than the SQL format and are faster to restore. See the [full list](https://www.postgresql.org/docs/current/app-pgdump.html) of `pg_dump` flags.

To take advantage of this, you can set the extra flags for `pg_dump` on the database connection(s) in your host configuration.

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

Additionally, you can change the file extension of the database dump file to signify that it is not a text SQL file.

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
config.backup.database_dump_file_extension = "backup".into(); // produces a FILENAME.backup database dump
# assert_eq!(config.backup.database_dump_file_extension, "backup");
```
