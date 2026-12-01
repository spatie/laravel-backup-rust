use crate::{
    Result,
    backup::{Lifecycle, Manifest},
    invalid,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, sync::Arc};

mod channels;
mod config;
pub use channels::{Discord, Recipient, Webhook};
pub use config::{
    DiscordConfig, MailConfig, MailSender, NotificationsConfig, SlackConfig, WebhookConfig,
};

/// A backup lifecycle event, dispatched by Laravel's typed event dispatcher.
#[derive(Clone, Debug)]
pub struct Event {
    /// Lifecycle event name.
    pub name: String,
    /// Event-specific metadata.
    pub payload: Value,
}

/// Notification severity, used for channel appearance.
#[derive(Clone, Debug)]
pub enum NotificationLevel {
    /// A successful operation or healthy destination.
    Success,
    /// A failed operation or unhealthy destination.
    Error,
}

/// The package's message content, delivered by Laravel's notification system.
#[derive(Clone, Debug)]
pub struct Notification {
    /// Mail subject or Slack heading.
    pub subject: String,
    /// Message title.
    pub title: String,
    /// Plain-text message body.
    pub body: String,
    /// Success or failure severity.
    pub level: NotificationLevel,
    /// Labeled inventory details.
    pub fields: Vec<(String, String)>,
    /// Structured webhook payload.
    pub data: Value,
}

/// Customizes content independently of Laravel's delivery channels.
pub trait NotificationFactory: Send + Sync {
    /// Build notification content for a lifecycle event.
    fn make(&self, event: &Event) -> Result<Notification>;
}
/// Builds messages from the bundled catalogs and inventory summaries.
#[derive(Debug)]
pub struct DefaultNotification {
    /// Catalog locale, falling back to English.
    pub locale: String,
    /// Application label in message templates.
    pub application_name: String,
    /// Timezone used to render inventory timestamps.
    pub timezone: chrono_tz::Tz,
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
                let backup_date = |backup: &Value| -> Result<String> {
                    let Some(date) = backup["date"].as_str() else {
                        return Ok(no_backups.clone());
                    };
                    Ok(date
                        .parse::<chrono::DateTime<chrono::Utc>>()
                        .map_err(|error| invalid(error.to_string()))?
                        .with_timezone(&self.timezone)
                        .format("%Y/%m/%d %H:%M:%S")
                        .to_string())
                };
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
                    ("newest_backup_date", backup_date(&summary["newest"])?),
                    ("oldest_backup_date", backup_date(&summary["oldest"])?),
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
/// Resolve a catalog entry, fall back to English, and replace `:name` placeholders.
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
/// Dispatches typed Laravel events and sends configured notifications.
#[derive(Clone)]
pub struct EventHandler {
    /// Per-event channel routes and content settings.
    pub config: NotificationsConfig,
    /// Timezone for inventory timestamps in messages.
    pub timezone: chrono_tz::Tz,
    /// Optional content factories keyed by event name.
    pub notifications: BTreeMap<String, Arc<dyn NotificationFactory>>,
    /// Mutable backup hooks and additional event handling.
    pub hooks: Arc<dyn Lifecycle>,
    /// Suppress notification delivery while keeping event dispatch enabled.
    pub disabled: bool,
}
impl std::fmt::Debug for EventHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventHandler")
            .field("config", &self.config)
            .field("timezone", &self.timezone)
            .field("notifications", &self.notifications.keys())
            .field("disabled", &self.disabled)
            .finish_non_exhaustive()
    }
}
impl EventHandler {
    /// Create an event handler with default content, UTC dates and no mutable hooks.
    pub fn new(config: NotificationsConfig) -> Self {
        Self {
            config,
            timezone: chrono_tz::UTC,
            notifications: BTreeMap::new(),
            hooks: Arc::new(()),
            disabled: false,
        }
    }
    /// Deliver configured notifications for an event without dispatching the event itself.
    pub async fn notify(&self, event: &Event) -> Result<()> {
        if self.disabled {
            return Ok(());
        }
        if let Some(channels) = self.config.notifications.get(&event.name) {
            let notification = self.notifications.get(&event.name).map_or_else(
                || {
                    DefaultNotification {
                        locale: self.config.locale.clone(),
                        application_name: self.config.application_name.clone().unwrap_or_else(
                            || {
                                let config = laravel::config();
                                format!("{} ({})", config.app.name, config.app.env)
                            },
                        ),
                        timezone: self.timezone,
                    }
                    .make(event)
                },
                |factory| factory.make(event),
            )?;
            for channel in channels {
                let recipients: Vec<_> = match channel.as_str() {
                    "mail" => {
                        if self.config.mail.to.is_empty() {
                            return Err(invalid("mail recipients must not be empty"));
                        }
                        self.config
                            .mail
                            .to
                            .iter()
                            .map(|address| Recipient::Mail {
                                address: address.clone(),
                                from: self.config.mail.from.clone(),
                            })
                            .collect()
                    }
                    "slack" => vec![Recipient::Slack(self.config.slack.clone())],
                    "discord" => vec![Recipient::Discord(self.config.discord.clone())],
                    "webhook" => vec![Recipient::Webhook(self.config.webhook.url.clone())],
                    "" => continue,
                    _ => {
                        return Err(invalid(format!(
                            "unsupported backup notification channel `{channel}`; use Laravel listeners for custom notifications"
                        )));
                    }
                };
                laravel::notification::to(&recipients)
                    .send(notification.clone())
                    .await?;
            }
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl Lifecycle for EventHandler {
    fn with_config(&self, config: &crate::Config) -> Result<Option<Arc<dyn Lifecycle>>> {
        let mut handler = self.clone();
        handler.config = config.notifications.clone();
        handler.timezone = config
            .backup
            .timezone
            .parse()
            .map_err(|_| invalid("invalid timezone"))?;
        Ok(Some(Arc::new(handler)))
    }
    fn dumping_database(
        &self,
        connection: &str,
        dumper: &mut spatie_db_dumper::DbDumper,
    ) -> Result<()> {
        self.hooks.dumping_database(connection, dumper)
    }
    async fn event(&self, name: &str, payload: Value) -> Result<()> {
        self.event_without_notifications(name, payload.clone())
            .await?;
        self.notify(&Event {
            name: name.into(),
            payload,
        })
        .await
    }
    async fn event_without_notifications(&self, name: &str, payload: Value) -> Result<()> {
        let event = Event {
            name: name.into(),
            payload,
        };
        crate::events::dispatch(name, event.payload.clone()).await?;
        laravel::event::dispatch(event.clone()).await?;
        self.hooks
            .event_without_notifications(name, event.payload)
            .await
    }
    fn manifest_was_created(&self, manifest: &mut Manifest) -> Result<()> {
        self.hooks.manifest_was_created(manifest)
    }
    fn zip_was_created(&self, path: &Path) -> Result<()> {
        self.hooks.zip_was_created(path)
    }
}
