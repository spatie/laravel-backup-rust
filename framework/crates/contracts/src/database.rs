use crate::{Error, Event, Events, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::marker::PhantomData;

pub type Attributes = Map<String, Value>;

#[derive(Debug, Clone, Copy)]
pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
    pub nullable: bool,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// An integer, auto-generated `id` is implicit.
    pub columns: Vec<Column>,
    pub unique: Vec<Vec<String>>,
}

pub trait Migration {
    fn name(&self) -> &'static str;
    fn up(&self, database: &mut dyn Database) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct Query {
    pub equals: Attributes,
    pub limit: Option<u32>,
    pub offset: u32,
}

/// Minimal relational operations. Results are ordered by integer id ascending.
pub trait Database {
    fn create_table(&mut self, table: &Table) -> Result<()>;
    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64>;
    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>>;
    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>>;
    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()>;
    fn delete(&mut self, table: &str, id: i64) -> Result<()>;
    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()>;
    /// Apply each unapplied migration atomically, including its journal entry.
    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct ModelRef {
    pub kind: String,
    pub id: i64,
}

/// Serialize models as objects. The `id` field must be `Option<i64>`.
pub trait Model: Serialize + DeserializeOwned {
    const TABLE: &'static str;
    fn id(&self) -> Option<i64>;
    fn set_id(&mut self, id: i64);
}

/// Explicit persistence in place of PHP inheritance, traits, and magic properties.
pub struct Models<'a, M> {
    database: &'a mut dyn Database,
    events: &'a dyn Events,
    model: PhantomData<M>,
}

impl<'a, M: Model> Models<'a, M> {
    pub fn new(database: &'a mut dyn Database, events: &'a dyn Events) -> Self {
        Self {
            database,
            events,
            model: PhantomData,
        }
    }

    pub fn save(&mut self, model: &mut M) -> Result<()> {
        let Value::Object(mut attributes) = serde_json::to_value(&*model)? else {
            return Err(Error::Invalid("models must serialize as objects".into()));
        };
        attributes.remove("id");
        let action = match model.id() {
            Some(id) => {
                self.database.update(M::TABLE, id, &attributes)?;
                "updated"
            }
            None => {
                model.set_id(self.database.insert(M::TABLE, &attributes)?);
                "created"
            }
        };
        self.events.dispatch(&Event {
            name: format!("model.{}.{}", M::TABLE, action),
            payload: serde_json::to_value(&*model)?,
        })
    }

    pub fn find(&self, id: i64) -> Result<Option<M>> {
        self.database
            .find(M::TABLE, id)?
            .map(|attributes| {
                serde_json::from_value(Value::Object(attributes)).map_err(Error::from)
            })
            .transpose()
    }

    pub fn query(&self, query: &Query) -> Result<Vec<M>> {
        self.database
            .query(M::TABLE, query)?
            .into_iter()
            .map(|attributes| Ok(serde_json::from_value(Value::Object(attributes))?))
            .collect()
    }

    pub fn delete(&mut self, model: &M) -> Result<()> {
        let id = model
            .id()
            .ok_or_else(|| Error::Invalid("model is not persisted".into()))?;
        self.database.delete(M::TABLE, id)?;
        self.events.dispatch(&Event {
            name: format!("model.{}.deleted", M::TABLE),
            payload: serde_json::to_value(model)?,
        })
    }
}
