use super::{Notification, NotificationLevel, config::*};
use laravel::notification::{
    self, Mail, Receives, ReceivesMail, ReceivesSlack, Selected, Slack, ToChannel, ToMail,
};
use serde_json::{Value, json};

/// A native Laravel notification channel. Its delivery job is registered by Laravel.
#[derive(Clone, Copy, Debug)]
pub struct Webhook;

#[notification::channel(name = "spatie.backup.webhook.v1")]
impl Webhook {
    async fn send(url: String, message: Value) -> laravel::Result<()> {
        let response = laravel::http::client::post(url)
            .json(message)
            .configure_transport(|transport| {
                transport.redirect(laravel::http::client::reqwest::redirect::Policy::none())
            })
            .send()
            .await
            .map_err(|_| laravel::Error::msg("backup webhook request failed"))?;
        if !response.successful() {
            return Err(laravel::Error::msg(format!(
                "backup webhook refused delivery with HTTP {}",
                response.status().as_u16()
            )));
        }
        Ok(())
    }
}

/// A native Laravel notification channel for Discord embeds.
#[derive(Clone, Copy, Debug)]
pub struct Discord;

#[notification::channel(name = "spatie.backup.discord.v1")]
impl Discord {
    async fn send(url: String, message: Value) -> laravel::Result<()> {
        Webhook::send(url, message).await
    }
}

/// Notification routes use Laravel's recipient contracts, not a separate sender runtime.
pub enum Recipient {
    /// Mail recipient with an optional backup-specific sender.
    Mail {
        /// Recipient email address.
        address: String,
        /// Sender override; `None` uses Laravel's configured sender.
        from: Option<MailSender>,
    },
    /// Slack channel or webhook recipient.
    Slack(SlackConfig),
    /// Discord webhook recipient.
    Discord(DiscordConfig),
    /// JSON webhook recipient.
    Webhook(String),
}

impl std::fmt::Debug for Recipient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mail { address, from } => f
                .debug_struct("Mail")
                .field("address", address)
                .field("from", from)
                .finish(),
            Self::Slack(config) => config.fmt(f),
            Self::Discord(config) => config.fmt(f),
            Self::Webhook(_) => f.debug_struct("Webhook").finish_non_exhaustive(),
        }
    }
}

impl ReceivesMail for Recipient {
    fn mail_address(&self) -> Option<laravel::mail::Address> {
        match self {
            Self::Mail { address, .. } => Some(laravel::mail::Address::new(address)),
            _ => None,
        }
    }
}
impl ReceivesSlack for Recipient {
    fn slack_route(&self) -> Option<laravel::slack::Route> {
        let Self::Slack(config) = self else {
            return None;
        };
        if let Some(channel) = &config.channel {
            Some(laravel::slack::Route::channel(channel))
        } else if !config.webhook_url.is_empty() {
            Some(laravel::slack::Route::webhook(&config.webhook_url))
        } else {
            None
        }
    }
}
impl Receives<Discord> for Recipient {
    fn route(&self) -> Option<String> {
        match self {
            Self::Discord(config) if !config.webhook_url.is_empty() => {
                Some(config.webhook_url.clone())
            }
            _ => None,
        }
    }
}
impl Receives<Webhook> for Recipient {
    fn route(&self) -> Option<String> {
        match self {
            Self::Webhook(url) if !url.is_empty() => Some(url.clone()),
            _ => None,
        }
    }
}

impl notification::Notification<Recipient> for Notification {
    type Channels = (Mail, Slack, Discord, Webhook);

    fn channels(&self, recipient: &Recipient, channels: &mut Selected<Self, Recipient>) {
        match recipient {
            Recipient::Mail { .. } => {
                channels.add(Mail);
            }
            Recipient::Slack(_) => {
                channels.add(Slack);
            }
            Recipient::Discord(_) => {
                channels.add(Discord);
            }
            Recipient::Webhook(_) => {
                channels.add(Webhook);
            }
        }
    }
}

impl ToMail<Recipient> for Notification {
    fn mail(&self, recipient: &Recipient) -> laravel::Result<impl laravel::mail::Mailable> {
        let fields = self
            .fields
            .iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut message = laravel::mail::Message::new()
            .subject(&self.subject)
            .text(format!("{}\n\n{}\n\n{fields}", self.title, self.body));
        if let Recipient::Mail {
            from: Some(from), ..
        } = recipient
        {
            message =
                message.from(laravel::mail::Address::new(&from.address).with_name(&from.name));
        }
        Ok(message)
    }
}

impl ToChannel<Slack, Recipient> for Notification {
    fn message(
        &self,
        recipient: &Recipient,
    ) -> laravel::Result<impl Into<laravel::slack::Message>> {
        let mut message = laravel::slack::Message::new(format!("{}\n{}", self.subject, self.body));
        if let Recipient::Slack(config) = recipient {
            if let Some(username) = &config.username {
                message = message.username(username);
            }
            if let Some(icon) = &config.icon {
                message = if icon.starts_with("http") {
                    message.icon_url(icon)
                } else {
                    message.icon_emoji(icon)
                };
            }
        }
        Ok(message)
    }
}

impl ToChannel<Webhook, Recipient> for Notification {
    fn message(&self, _: &Recipient) -> laravel::Result<impl Into<Value>> {
        Ok(self.data.clone())
    }
}

impl ToChannel<Discord, Recipient> for Notification {
    fn message(&self, recipient: &Recipient) -> laravel::Result<impl Into<Value>> {
        let fields: Vec<_> = self
            .fields
            .iter()
            .take(25)
            .map(|(name, value)| {
                json!({
                    "name": limit(name, 256), "value": limit(value, 1024), "inline": true
                })
            })
            .collect();
        let mut message = json!({"embeds": [{
            "title": limit(&self.title, 256),
            "description": limit(&self.body, 4096),
            "fields": fields,
            "color": match self.level { NotificationLevel::Success => 0x0b6623, NotificationLevel::Error => 0xe32929 },
        }]});
        if let Recipient::Discord(config) = recipient {
            if !config.username.is_empty() {
                message["username"] = json!(config.username);
            }
            if !config.avatar_url.is_empty() {
                message["avatar_url"] = json!(config.avatar_url);
            }
        }
        Ok(message)
    }
}

fn limit(text: &str, maximum: usize) -> String {
    text.chars().take(maximum).collect()
}
