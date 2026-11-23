use crate::{
    Result,
    backup::{Lifecycle, Manifest},
    invalid,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Event, Events,
    notifications::{Notification, NotificationChannel, NotificationLevel},
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    pub notifications: BTreeMap<String, Vec<String>>,
    pub routes: BTreeMap<String, Value>,
    pub locale: String,
    pub application_name: String,
}
impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            notifications: [
                "BackupHasFailed",
                "BackupWasSuccessful",
                "CleanupHasFailed",
                "CleanupWasSuccessful",
                "HealthyBackupWasFound",
                "UnhealthyBackupWasFound",
            ]
            .into_iter()
            .map(|event| (event.into(), vec!["mail".into()]))
            .collect(),
            routes: BTreeMap::from([(
                "mail".into(),
                json!({"to": "your@example.com", "from": "Example <hello@example.com>"}),
            )]),
            locale: "en".into(),
            application_name: "Laravel (production)".into(),
        }
    }
}
pub trait Notifiable: Send + Sync {
    fn route_notification_for(&self, channel: &str, event: &Event) -> Result<Value>;
}
impl Notifiable for NotificationsConfig {
    fn route_notification_for(&self, channel: &str, _event: &Event) -> Result<Value> {
        self.routes
            .get(channel)
            .cloned()
            .ok_or_else(|| invalid(format!("notification route `{channel}` is not configured")))
    }
}
pub trait NotificationFactory: Send + Sync {
    fn make(&self, event: &Event) -> Result<Notification>;
}
pub struct DefaultNotification {
    pub locale: String,
    pub application_name: String,
}
impl NotificationFactory for DefaultNotification {
    fn make(&self, event: &Event) -> Result<Notification> {
        let disk = event
            .payload
            .get("disk_name")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let kind = match event.name.as_str() {
            "BackupWasSuccessful" => "backup_successful",
            "BackupHasFailed" => "backup_failed",
            "CleanupWasSuccessful" => "cleanup_successful",
            "CleanupHasFailed" => "cleanup_failed",
            "HealthyBackupWasFound" => "healthy_backup_found",
            "UnhealthyBackupWasFound" => "unhealthy_backup_found",
            _ => return Err(invalid("unknown notification event")),
        };
        let problem = event
            .payload
            .get("failure_messages")
            .and_then(Value::as_array)
            .map(|failures| {
                failures
                    .iter()
                    .map(|failure| {
                        format!(
                            "[{}] {}",
                            failure["check"].as_str().unwrap_or_default(),
                            failure["message"].as_str().unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let replacements = BTreeMap::from([
            ("application_name", self.application_name.as_str()),
            ("disk_name", disk),
            ("problem", problem.as_str()),
        ]);
        let subject = translate(&self.locale, &format!("{kind}_subject"), &replacements)?;
        let title = if kind.ends_with("failed") {
            subject.clone()
        } else {
            translate(
                &self.locale,
                &format!("{kind}_subject_title"),
                &replacements,
            )?
        };
        let mut body = translate(&self.locale, &format!("{kind}_body"), &replacements)?;
        if let Some(error) = event.payload.get("error").and_then(Value::as_str) {
            body.push_str(&format!("\n{error}"));
        }
        if !problem.is_empty() {
            body.push_str(&format!("\n{problem}"));
        }
        let mut fields = Vec::new();
        if let Some(backup_name) = event.payload.get("backup_name").and_then(Value::as_str) {
            for (key, value) in [
                ("application_name", self.application_name.clone()),
                ("backup_name", backup_name.into()),
                ("disk", disk.into()),
            ] {
                fields.push((translate(&self.locale, key, &BTreeMap::new())?, value));
            }
        }
        if let Some(summary) = event.payload.get("backup_summary") {
            if let Some(error) = summary.get("error").and_then(Value::as_str) {
                body.push_str(&format!("\n{error}"));
            } else {
                let no_backups = translate(&self.locale, "no_backups_info", &BTreeMap::new())?;
                for (key, value) in [
                    (
                        "newest_backup_size",
                        summary["newest"]["size_in_bytes"]
                            .as_u64()
                            .map(human_size)
                            .unwrap_or_else(|| no_backups.clone()),
                    ),
                    ("number_of_backups", summary["count"].to_string()),
                    (
                        "total_storage_used",
                        human_size(summary["size"].as_u64().unwrap_or(0)),
                    ),
                    (
                        "newest_backup_date",
                        summary["newest"]["date"]
                            .as_str()
                            .unwrap_or(&no_backups)
                            .into(),
                    ),
                    (
                        "oldest_backup_date",
                        summary["oldest"]["date"]
                            .as_str()
                            .unwrap_or(&no_backups)
                            .into(),
                    ),
                ] {
                    fields.push((translate(&self.locale, key, &BTreeMap::new())?, value));
                }
            }
        }
        let mut data = json!({"type": kind, "application_name": self.application_name, "disk_name": event.payload.get("disk_name"), "backup_name": event.payload.get("backup_name")});
        if kind.ends_with("failed") {
            data["exception"] = event.payload.get("error").cloned().unwrap_or(Value::Null);
        }
        if kind == "unhealthy_backup_found" {
            data["failures"] = event
                .payload
                .get("failure_messages")
                .cloned()
                .unwrap_or_else(|| json!([]));
        }
        Ok(Notification {
            subject,
            title,
            body,
            level: if kind.ends_with("failed") || kind == "unhealthy_backup_found" {
                NotificationLevel::Error
            } else {
                NotificationLevel::Success
            },
            fields,
            data,
        })
    }
}
fn human_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB", "EB"] {
        if value < 1024.0 || unit == "EB" {
            return format!("{value:.2} {unit}");
        }
        value /= 1024.0;
    }
    unreachable!()
}
pub fn translate(locale: &str, key: &str, replacements: &BTreeMap<&str, &str>) -> Result<String> {
    static TRANSLATIONS: std::sync::OnceLock<BTreeMap<String, BTreeMap<String, String>>> =
        std::sync::OnceLock::new();
    let translations = TRANSLATIONS.get_or_init(|| {
        serde_json::from_str(include_str!("translations.json"))
            .expect("bundled translation data is valid JSON")
    });
    let mut value = translations
        .get(locale)
        .and_then(|values| values.get(key))
        .or_else(|| translations.get("en").and_then(|values| values.get(key)))
        .ok_or_else(|| invalid(format!("missing translation `{key}`")))?
        .clone();
    for (key, replacement) in replacements {
        value = value.replace(&format!(":{key}"), replacement);
    }
    Ok(value)
}
#[derive(Clone)]
pub struct EventHandler {
    pub config: NotificationsConfig,
    pub channels: BTreeMap<String, Arc<dyn NotificationChannel>>,
    pub notifiable: Option<Arc<dyn Notifiable>>,
    pub notifications: BTreeMap<String, Arc<dyn NotificationFactory>>,
    pub events: Option<Arc<dyn Events + Send + Sync>>,
    pub hooks: Arc<dyn Lifecycle>,
    pub disabled: bool,
}
impl EventHandler {
    pub fn new(config: NotificationsConfig) -> Self {
        Self {
            notifiable: None,
            config,
            channels: BTreeMap::new(),
            notifications: BTreeMap::new(),
            events: None,
            hooks: Arc::new(()),
            disabled: false,
        }
    }
    pub fn notify(&self, event: &Event) -> Result<()> {
        if self.disabled {
            return Ok(());
        }
        if let Some(channels) = self.config.notifications.get(&event.name) {
            let notification = self.notifications.get(&event.name).map_or_else(
                || {
                    DefaultNotification {
                        locale: self.config.locale.clone(),
                        application_name: self.config.application_name.clone(),
                    }
                    .make(event)
                },
                |factory| factory.make(event),
            )?;
            for channel in channels {
                self.channels
                    .get(channel)
                    .ok_or_else(|| {
                        invalid(format!(
                            "notification channel `{channel}` is not registered"
                        ))
                    })?
                    .send(
                        &self
                            .notifiable
                            .as_deref()
                            .unwrap_or(&self.config)
                            .route_notification_for(channel, event)?,
                        &notification,
                    )?;
            }
        }
        Ok(())
    }
}
impl Lifecycle for EventHandler {
    fn with_config(&self, config: &crate::Config) -> Option<Arc<dyn Lifecycle>> {
        let mut handler = self.clone();
        handler.config = config.notifications.clone();
        Some(Arc::new(handler))
    }
    fn dumping_database(
        &self,
        connection: &str,
        dumper: &mut spatie_db_dumper::DbDumper,
    ) -> Result<()> {
        self.hooks.dumping_database(connection, dumper)
    }
    fn event(&self, name: &str, payload: Value) -> Result<()> {
        self.event_without_notifications(name, payload.clone())?;
        self.notify(&Event {
            name: name.into(),
            payload,
        })
    }
    fn event_without_notifications(&self, name: &str, payload: Value) -> Result<()> {
        let event = Event {
            name: name.into(),
            payload,
        };
        if let Some(events) = &self.events {
            events.dispatch(&event)?;
        }
        self.hooks.event_without_notifications(name, event.payload)
    }
    fn manifest_was_created(&self, manifest: &mut Manifest) -> Result<()> {
        self.hooks.manifest_was_created(manifest)
    }
    fn zip_was_created(&self, path: &Path) -> Result<()> {
        self.hooks.zip_was_created(path)
    }
}
