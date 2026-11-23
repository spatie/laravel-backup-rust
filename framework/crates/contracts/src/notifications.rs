use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Notification {
    pub subject: String,
    pub title: String,
    pub body: String,
    pub level: NotificationLevel,
    pub fields: Vec<(String, String)>,
    pub data: Value,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationLevel {
    Success,
    Warning,
    Error,
}
pub trait NotificationChannel: Send + Sync {
    fn send(&self, route: &Value, notification: &Notification) -> Result<()>;
}
