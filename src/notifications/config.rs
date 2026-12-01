use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Message content and per-event delivery routes for Laravel notifications.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    /// Event names mapped to `mail`, `slack`, `discord` or `webhook` channel names.
    pub notifications: BTreeMap<String, Vec<String>>,
    /// Mail recipients and optional sender override.
    pub mail: MailConfig,
    /// Slack route and appearance.
    pub slack: SlackConfig,
    /// Discord webhook and appearance.
    pub discord: DiscordConfig,
    /// Generic JSON webhook route.
    pub webhook: WebhookConfig,
    /// Message catalog locale, falling back to English for missing entries.
    pub locale: String,
    /// Application label used in message templates. None inherits the final app name/environment.
    pub application_name: Option<String>,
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
            mail: MailConfig::default(),
            slack: SlackConfig::default(),
            discord: DiscordConfig::default(),
            webhook: WebhookConfig::default(),
            locale: "en".into(),
            application_name: None,
        }
    }
}

/// Backup mail recipients and sender.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailConfig {
    /// Recipients. JSON accepts a single string or an array of strings.
    #[serde(deserialize_with = "addresses")]
    pub to: Vec<String>,
    /// None uses the application's native mail sender.
    pub from: Option<MailSender>,
}

impl Default for MailConfig {
    fn default() -> Self {
        Self {
            to: vec!["your@example.com".into()],
            from: None,
        }
    }
}

fn addresses<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Addresses {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Addresses::deserialize(deserializer)? {
        Addresses::One(address) => vec![address],
        Addresses::Many(addresses) => addresses,
    })
}

/// Backup-specific mail sender, overriding Laravel's default sender.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailSender {
    /// Sender email address.
    pub address: String,
    /// Optional sender display name.
    #[serde(default)]
    pub name: String,
}

/// Slack delivery settings. Debug output omits webhook credentials.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SlackConfig {
    /// Webhook URL, used when no channel is configured.
    pub webhook_url: String,
    /// Channel route using Laravel's configured Slack client.
    pub channel: Option<String>,
    /// Optional bot username.
    pub username: Option<String>,
    /// Optional icon URL or emoji.
    pub icon: Option<String>,
}

/// Discord delivery settings. Debug output omits webhook credentials.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiscordConfig {
    /// Discord webhook endpoint.
    pub webhook_url: String,
    /// Bot username; empty uses the webhook's default.
    pub username: String,
    /// Bot avatar URL; empty uses the webhook's default.
    pub avatar_url: String,
}

/// JSON webhook settings. Debug output omits the endpoint.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebhookConfig {
    /// Endpoint receiving the notification's structured data.
    pub url: String,
}

impl std::fmt::Debug for SlackConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackConfig").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for DiscordConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordConfig").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for WebhookConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookConfig").finish_non_exhaustive()
    }
}
