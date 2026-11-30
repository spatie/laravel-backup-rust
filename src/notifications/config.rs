use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    pub notifications: BTreeMap<String, Vec<String>>,
    pub mail: MailConfig,
    pub slack: SlackConfig,
    pub discord: DiscordConfig,
    pub webhook: WebhookConfig,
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
            mail: MailConfig::default(),
            slack: SlackConfig::default(),
            discord: DiscordConfig::default(),
            webhook: WebhookConfig::default(),
            locale: "en".into(),
            application_name: "Laravel (production)".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailConfig {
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailSender {
    pub address: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SlackConfig {
    pub webhook_url: String,
    pub channel: Option<String>,
    pub username: Option<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiscordConfig {
    pub webhook_url: String,
    pub username: String,
    pub avatar_url: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebhookConfig {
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
