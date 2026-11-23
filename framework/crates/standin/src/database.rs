use rusqlite::{Connection, params, params_from_iter, types::Value as SqlValue};
use serde_json::Value;
use spatie_laravel_contracts::{
    Error, Result,
    database::{Attributes, ColumnType, Database, Migration, Query, Table},
};
use std::{collections::HashSet, path::Path, rc::Rc};

/// SQLite is a real local backend; it is not an Eloquent or SQL-dialect compatibility layer.
pub struct SqliteDatabase {
    connection: Rc<Connection>,
}

fn backend(error: rusqlite::Error) -> Error {
    Error::Backend(error.to_string())
}

fn identifier(name: &str) -> Result<String> {
    if name.is_empty()
        || name.to_ascii_lowercase().starts_with("_standin_")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || name.as_bytes()[0].is_ascii_digit()
    {
        return Err(Error::Invalid(format!("invalid SQL identifier: {name}")));
    }
    Ok(format!("\"{name}\""))
}

struct Field {
    name: String,
    kind: String,
    nullable: bool,
}

impl SqliteDatabase {
    pub fn memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory().map_err(backend)?)
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_connection(Connection::open(path).map_err(backend)?)
    }

    fn from_connection(connection: Connection) -> Result<Self> {
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS _standin_migrations (name TEXT PRIMARY KEY NOT NULL);",
            )
            .map_err(backend)?;
        Ok(Self {
            connection: Rc::new(connection),
        })
    }

    fn fields(&self, table: &str) -> Result<Vec<Field>> {
        let mut statement = self
            .connection
            .prepare(&format!("PRAGMA table_info({})", identifier(table)?))
            .map_err(backend)?;
        let fields = statement
            .query_map([], |row| {
                Ok(Field {
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    nullable: row.get::<_, i64>(3)? == 0,
                })
            })
            .map_err(backend)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(backend)?;
        if fields.is_empty() {
            return Err(Error::NotFound(table.into()));
        }
        Ok(fields)
    }

    fn encode(fields: &[Field], key: &str, value: &Value) -> Result<SqlValue> {
        let field = fields
            .iter()
            .find(|field| field.name == key)
            .ok_or_else(|| Error::Invalid(format!("unknown column: {key}")))?;
        let encoded = match (field.kind.as_str(), value) {
            (_, Value::Null) if field.nullable => SqlValue::Null,
            ("TEXT", Value::String(value)) => SqlValue::Text(value.clone()),
            ("INTEGER", Value::Number(value)) if value.is_i64() => {
                SqlValue::Integer(value.as_i64().unwrap())
            }
            ("BOOLEAN", Value::Bool(value)) => SqlValue::Integer(i64::from(*value)),
            ("JSON", value) if !value.is_null() => SqlValue::Text(serde_json::to_string(value)?),
            _ => {
                return Err(Error::Invalid(format!(
                    "invalid value for {key} ({})",
                    field.kind
                )));
            }
        };
        Ok(encoded)
    }

    fn write_values(
        &self,
        table: &str,
        attributes: &Attributes,
    ) -> Result<(Vec<String>, Vec<SqlValue>)> {
        if attributes.contains_key("id") {
            return Err(Error::Invalid("id is managed by the database".into()));
        }
        let fields = self.fields(table)?;
        let values = attributes
            .iter()
            .map(|(key, value)| Ok((identifier(key)?, Self::encode(&fields, key, value)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(values.into_iter().unzip())
    }
}

impl Database for SqliteDatabase {
    fn create_table(&mut self, table: &Table) -> Result<()> {
        let mut names = HashSet::from(["id".to_owned()]);
        let mut definitions = vec!["id INTEGER PRIMARY KEY AUTOINCREMENT".to_owned()];
        for column in &table.columns {
            if !names.insert(column.name.clone()) {
                return Err(Error::Duplicate(column.name.clone()));
            }
            let kind = match column.kind {
                ColumnType::Text => "TEXT",
                ColumnType::Integer => "INTEGER",
                ColumnType::Boolean => "BOOLEAN",
                ColumnType::Json => "JSON",
            };
            definitions.push(format!(
                "{} {kind}{}",
                identifier(&column.name)?,
                if column.nullable { "" } else { " NOT NULL" }
            ));
        }
        for unique in &table.unique {
            if unique.is_empty() || unique.iter().any(|name| !names.contains(name)) {
                return Err(Error::Invalid(
                    "unique index must reference existing columns".into(),
                ));
            }
            let columns = unique
                .iter()
                .map(|name| identifier(name))
                .collect::<Result<Vec<_>>>()?;
            definitions.push(format!("UNIQUE ({})", columns.join(", ")));
        }
        self.connection
            .execute_batch(&format!(
                "CREATE TABLE {} ({})",
                identifier(&table.name)?,
                definitions.join(", ")
            ))
            .map_err(backend)
    }

    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64> {
        let (columns, values) = self.write_values(table, attributes)?;
        let sql = if columns.is_empty() {
            format!("INSERT INTO {} DEFAULT VALUES", identifier(table)?)
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({})",
                identifier(table)?,
                columns.join(", "),
                vec!["?"; columns.len()].join(", ")
            )
        };
        self.connection
            .execute(&sql, params_from_iter(values))
            .map_err(backend)?;
        Ok(self.connection.last_insert_rowid())
    }

    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>> {
        self.query(
            table,
            &Query {
                equals: Attributes::from_iter([("id".into(), Value::from(id))]),
                limit: Some(1),
                ..Query::default()
            },
        )
        .map(|mut rows| rows.pop())
    }

    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        let fields = self.fields(table)?;
        let mut values = Vec::new();
        let mut predicates = Vec::new();
        for (key, value) in &query.equals {
            values.push(Self::encode(&fields, key, value)?);
            predicates.push(format!("{} IS ?", identifier(key)?));
        }
        let filter = if predicates.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", predicates.join(" AND "))
        };
        let sql = format!(
            "SELECT * FROM {}{filter} ORDER BY id ASC LIMIT ? OFFSET ?",
            identifier(table)?
        );
        values.push(SqlValue::Integer(query.limit.map(i64::from).unwrap_or(-1)));
        values.push(SqlValue::Integer(i64::from(query.offset)));
        let mut statement = self.connection.prepare(&sql).map_err(backend)?;
        let mut rows = statement.query(params_from_iter(values)).map_err(backend)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(backend)? {
            let mut attributes = Attributes::new();
            for (index, field) in fields.iter().enumerate() {
                let sql_value: SqlValue = row.get(index).map_err(backend)?;
                let value = match (field.kind.as_str(), sql_value) {
                    (_, SqlValue::Null) => Value::Null,
                    ("BOOLEAN", SqlValue::Integer(value)) => Value::Bool(value != 0),
                    ("JSON", SqlValue::Text(value)) => serde_json::from_str(&value)?,
                    (_, SqlValue::Integer(value)) => Value::from(value),
                    (_, SqlValue::Text(value)) => Value::String(value),
                    _ => {
                        return Err(Error::Invalid(format!(
                            "unsupported stored type for {}",
                            field.name
                        )));
                    }
                };
                attributes.insert(field.name.clone(), value);
            }
            result.push(attributes);
        }
        Ok(result)
    }

    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()> {
        let (columns, mut values) = self.write_values(table, attributes)?;
        if columns.is_empty() {
            return self
                .find(table, id)?
                .map(|_| ())
                .ok_or_else(|| Error::NotFound(format!("{table}:{id}")));
        }
        let assignments = columns
            .iter()
            .map(|column| format!("{column} = ?"))
            .collect::<Vec<_>>()
            .join(", ");
        values.push(SqlValue::Integer(id));
        let changed = self
            .connection
            .execute(
                &format!(
                    "UPDATE {} SET {assignments} WHERE id = ?",
                    identifier(table)?
                ),
                params_from_iter(values),
            )
            .map_err(backend)?;
        if changed == 0 {
            return Err(Error::NotFound(format!("{table}:{id}")));
        }
        Ok(())
    }

    fn delete(&mut self, table: &str, id: i64) -> Result<()> {
        let changed = self
            .connection
            .execute(
                &format!("DELETE FROM {} WHERE id = ?", identifier(table)?),
                [id],
            )
            .map_err(backend)?;
        if changed == 0 {
            return Err(Error::NotFound(format!("{table}:{id}")));
        }
        Ok(())
    }

    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()> {
        let connection = self.connection.clone();
        let transaction = connection.unchecked_transaction().map_err(backend)?;
        work(self)?;
        transaction.commit().map_err(backend)
    }

    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()> {
        let mut names = HashSet::new();
        for migration in migrations {
            if migration.name().is_empty() || !names.insert(migration.name()) {
                return Err(Error::Invalid(
                    "migration names must be nonempty and unique".into(),
                ));
            }
        }
        for migration in migrations {
            let connection = self.connection.clone();
            self.transaction(&mut |database| {
                let applied: bool = connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM _standin_migrations WHERE name = ?)",
                        [migration.name()],
                        |row| row.get(0),
                    )
                    .map_err(backend)?;
                if !applied {
                    migration.up(database)?;
                    connection
                        .execute(
                            "INSERT INTO _standin_migrations (name) VALUES (?)",
                            params![migration.name()],
                        )
                        .map_err(backend)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}
