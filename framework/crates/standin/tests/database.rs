use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Error, Events, Result,
    database::{
        Attributes, Column, ColumnType, Database, Migration, Model, ModelRef, Models, Query, Table,
    },
};
use spatie_laravel_standin::{adapters::LocalEvents, database::SqliteDatabase};
use std::sync::{Arc, Mutex};

struct CreateNotes;

impl Migration for CreateNotes {
    fn name(&self) -> &'static str {
        "001_create_notes"
    }
    fn up(&self, database: &mut dyn Database) -> Result<()> {
        database.create_table(&Table {
            name: "notes".into(),
            columns: vec![
                Column {
                    name: "tenant".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                },
                Column {
                    name: "title".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                },
                Column {
                    name: "published".into(),
                    kind: ColumnType::Boolean,
                    nullable: false,
                },
                Column {
                    name: "rank".into(),
                    kind: ColumnType::Integer,
                    nullable: false,
                },
                Column {
                    name: "owner".into(),
                    kind: ColumnType::Json,
                    nullable: true,
                },
            ],
            unique: vec![vec!["tenant".into(), "title".into()]],
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Note {
    id: Option<i64>,
    tenant: String,
    title: String,
    published: bool,
    rank: i64,
    owner: Option<ModelRef>,
}

impl Model for Note {
    const TABLE: &'static str = "notes";
    fn id(&self) -> Option<i64> {
        self.id
    }
    fn set_id(&mut self, id: i64) {
        self.id = Some(id);
    }
}

fn attributes(title: &str, tenant: &str) -> Attributes {
    json!({"tenant":tenant, "title":title, "published":false, "rank":-7, "owner":null})
        .as_object()
        .unwrap()
        .clone()
}

#[test]
fn models_round_trip_json_and_emit_persisted_lifecycle_payloads() -> Result<()> {
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&CreateNotes])?;
    let received = Arc::new(Mutex::new(Vec::new()));
    let mut events = LocalEvents::default();
    for name in [
        "model.notes.created",
        "model.notes.updated",
        "model.notes.deleted",
    ] {
        let captured = received.clone();
        events.listen(
            name,
            Arc::new(move |event| {
                captured.lock().unwrap().push(event.clone());
                Ok(())
            }),
        );
    }
    let mut note = Note {
        id: None,
        tenant: "acme".into(),
        title: "O'Reilly; DROP TABLE notes; --".into(),
        published: false,
        rank: -9,
        owner: Some(ModelRef {
            kind: "users".into(),
            id: 42,
        }),
    };
    let mut notes = Models::new(&mut database, &events);
    notes.save(&mut note)?;
    let id = note.id.unwrap();
    assert_eq!(notes.find(id)?, Some(note.clone()));
    note.published = true;
    note.owner = None;
    notes.save(&mut note)?;
    assert_eq!(notes.find(id)?, Some(note.clone()));
    assert_eq!(notes.query(&Query::default())?, vec![note.clone()]);
    notes.delete(&note)?;
    assert_eq!(notes.find(id)?, None);
    assert!(notes.save(&mut note).is_err());
    let received = received.lock().unwrap();
    assert_eq!(
        received
            .iter()
            .map(|event| event.name.as_str())
            .collect::<Vec<_>>(),
        [
            "model.notes.created",
            "model.notes.updated",
            "model.notes.deleted"
        ]
    );
    assert_eq!(received[0].payload["id"], json!(id));
    assert_eq!(
        received[0].payload["owner"],
        json!({"kind":"users", "id":42})
    );
    assert_eq!(received[1].payload["published"], json!(true));
    assert_eq!(received[2].payload["owner"], Value::Null);
    Ok(())
}

#[test]
fn queries_filter_all_predicates_and_paginate_in_id_order() -> Result<()> {
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&CreateNotes])?;
    database.insert("notes", &attributes("first", "acme"))?;
    database.insert("notes", &attributes("other tenant", "other"))?;
    let third = database.insert("notes", &attributes("third", "acme"))?;
    database.insert("notes", &attributes("fourth", "acme"))?;
    let query = Query {
        equals: json!({"tenant":"acme", "published":false, "owner":null})
            .as_object()
            .unwrap()
            .clone(),
        limit: Some(1),
        offset: 1,
    };
    let rows = database.query("notes", &query)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], json!(third));
    assert_eq!(rows[0]["title"], json!("third"));
    assert!(
        database
            .query(
                "notes",
                &Query {
                    limit: Some(0),
                    ..Query::default()
                }
            )?
            .is_empty()
    );
    assert_eq!(
        database.query(
            "notes",
            &Query {
                offset: 3,
                ..Query::default()
            }
        )?[0]["title"],
        json!("fourth")
    );
    Ok(())
}

#[test]
fn schema_constraints_reject_invalid_writes_without_losing_existing_data() -> Result<()> {
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&CreateNotes])?;
    let id = database.insert("notes", &attributes("same title", "acme"))?;
    database.insert("notes", &attributes("same title", "other"))?;
    assert!(
        database
            .insert("notes", &attributes("same title", "acme"))
            .is_err()
    );
    for (key, value) in [
        ("published", json!(1)),
        ("rank", json!(1.5)),
        ("rank", json!(u64::MAX)),
        ("title", json!(false)),
        ("title", Value::Null),
        ("unknown", json!("bad")),
        ("id", json!(90)),
    ] {
        let mut invalid = attributes("invalid", "acme");
        invalid.insert(key.into(), value);
        assert!(database.insert("notes", &invalid).is_err(), "{key}");
    }
    assert!(database.insert("notes", &Attributes::new()).is_err());
    assert!(
        database
            .query("notes; DROP TABLE notes", &Query::default())
            .is_err()
    );
    for table in ["_standin_migrations", "_STANDIN_MIGRATIONS"] {
        assert!(database.query(table, &Query::default()).is_err());
        assert!(
            database
                .insert(table, json!({"name":"poisoned"}).as_object().unwrap())
                .is_err()
        );
    }
    assert_eq!(
        database.find("notes", id)?.unwrap()["title"],
        json!("same title")
    );
    assert_eq!(database.query("notes", &Query::default())?.len(), 2);
    assert!(
        database
            .update("notes", 999, &attributes("absent", "acme"))
            .is_err()
    );
    assert!(database.delete("notes", 999).is_err());
    Ok(())
}

#[test]
fn failed_transactions_roll_back_and_the_connection_remains_usable() -> Result<()> {
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&CreateNotes])?;
    let kept = database.insert("notes", &attributes("kept", "acme"))?;
    let result = database.transaction(&mut |database| {
        database.update("notes", kept, &attributes("changed", "acme"))?;
        database.insert("notes", &attributes("rolled back", "acme"))?;
        Err(Error::Invalid("abort".into()))
    });
    assert!(result.is_err());
    assert_eq!(
        database.query("notes", &Query::default())?,
        vec![database.find("notes", kept)?.unwrap()]
    );
    assert_eq!(
        database.find("notes", kept)?.unwrap()["title"],
        json!("kept")
    );
    database.transaction(&mut |database| {
        database.insert("notes", &attributes("committed", "acme"))?;
        Ok(())
    })?;
    assert_eq!(database.query("notes", &Query::default())?.len(), 2);
    Ok(())
}

struct RetriableMigration {
    fail: bool,
}

impl Migration for RetriableMigration {
    fn name(&self) -> &'static str {
        "002_retriable"
    }
    fn up(&self, database: &mut dyn Database) -> Result<()> {
        database.create_table(&Table {
            name: "probe".into(),
            columns: vec![],
            unique: vec![],
        })?;
        if self.fail {
            return Err(Error::Invalid("migration failed".into()));
        }
        database.insert("probe", &Attributes::new())?;
        Ok(())
    }
}

#[test]
fn migration_schema_and_journal_rollback_together_and_survive_reopen() -> Result<()> {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("database.sqlite");
    {
        let mut database = SqliteDatabase::open(&path)?;
        database.migrate(&[&CreateNotes])?;
        database.insert("notes", &attributes("persisted", "acme"))?;
        assert!(
            database
                .migrate(&[&RetriableMigration { fail: true }])
                .is_err()
        );
        assert!(database.query("probe", &Query::default()).is_err());
        database.migrate(&[&RetriableMigration { fail: false }])?;
    }
    let mut reopened = SqliteDatabase::open(&path)?;
    reopened.migrate(&[&CreateNotes, &RetriableMigration { fail: false }])?;
    assert_eq!(
        reopened.query("notes", &Query::default())?[0]["title"],
        json!("persisted")
    );
    assert_eq!(reopened.query("probe", &Query::default())?.len(), 1);
    Ok(())
}

#[test]
fn listener_failure_is_visible_but_not_an_implicit_database_rollback() -> Result<()> {
    let mut database = SqliteDatabase::memory()?;
    database.migrate(&[&CreateNotes])?;
    let mut events = LocalEvents::default();
    events.listen(
        "model.notes.created",
        Arc::new(|_| Err(Error::Backend("listener failed".into()))),
    );
    let mut note = Note {
        id: None,
        tenant: "acme".into(),
        title: "written".into(),
        published: false,
        rank: 1,
        owner: None,
    };
    assert!(Models::new(&mut database, &events).save(&mut note).is_err());
    assert!(database.find("notes", note.id.unwrap())?.is_some());
    Ok(())
}
