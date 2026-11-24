use lettre::Transport;
use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Error, Result,
    notifications::{Notification, NotificationChannel, NotificationLevel},
};
use std::time::Duration;

pub struct WebhookChannel {
    pub kind: WebhookKind,
    client: reqwest::blocking::Client,
}
pub enum WebhookKind {
    Slack,
    Discord,
    Json,
}
impl WebhookChannel {
    pub fn new(kind: WebhookKind) -> Result<Self> {
        Ok(Self {
            kind,
            client: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(backend)?,
        })
    }
}
impl NotificationChannel for WebhookChannel {
    fn send(&self, route: &Value, notification: &Notification) -> Result<()> {
        let url = route
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Invalid("webhook URL is required".into()))?;
        let mut payload = match self.kind {
            WebhookKind::Slack => {
                let color = match notification.level {
                    NotificationLevel::Success => "good",
                    NotificationLevel::Warning => "warning",
                    NotificationLevel::Error => "danger",
                };
                json!({"text": notification.title, "attachments": [{"color": color, "text": notification.body, "fields": notification.fields.iter().map(|(title, value)| json!({"title": title, "value": value, "short": true})).collect::<Vec<_>>()}]})
            }
            WebhookKind::Discord => {
                let color = match notification.level {
                    NotificationLevel::Success => 0x0b6623,
                    NotificationLevel::Warning => 0xfd6a02,
                    NotificationLevel::Error => 0xe32929,
                };
                json!({"embeds": [{"title": notification.title.chars().take(250).collect::<String>(), "description": notification.body.chars().take(4000).collect::<String>(), "type": "rich", "color": color, "fields": notification.fields.iter().take(25).map(|(name, value)| json!({"name": name.chars().take(250).collect::<String>(), "value": value.chars().take(1000).collect::<String>(), "inline": true})).collect::<Vec<_>>()}]})
            }
            WebhookKind::Json => notification.data.clone(),
        };
        for key in match self.kind {
            WebhookKind::Slack => &["channel", "username", "icon_emoji"][..],
            WebhookKind::Discord => &["username", "avatar_url"][..],
            WebhookKind::Json => &[][..],
        } {
            if let Some(value) = route
                .get(key)
                .filter(|v| !v.is_null() && v.as_str() != Some(""))
            {
                payload[*key] = value.clone();
            }
        }
        let response = self
            .client
            .post(url)
            .json(&payload)
            .send()
            .map_err(|error| backend(error.without_url()))?;
        if !response.status().is_success() {
            return Err(Error::Backend(format!(
                "webhook returned HTTP {}",
                response.status()
            )));
        }
        Ok(())
    }
}
pub struct MailChannel {
    pub transport: lettre::SmtpTransport,
}
impl NotificationChannel for MailChannel {
    fn send(&self, route: &Value, notification: &Notification) -> Result<()> {
        let mut message = lettre::Message::builder().subject(&notification.subject);
        let from = route
            .get("from")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Invalid("mail from is required".into()))?;
        message = message.from(from.parse().map_err(backend)?);
        let to = route
            .get("to")
            .ok_or_else(|| Error::Invalid("mail to is required".into()))?;
        let addresses: Vec<&str> = if let Some(to) = to.as_str() {
            vec![to]
        } else {
            to.as_array()
                .ok_or_else(|| Error::Invalid("mail recipients must be a string or array".into()))?
                .iter()
                .map(|v| {
                    v.as_str()
                        .ok_or_else(|| Error::Invalid("invalid recipient".into()))
                })
                .collect::<Result<_>>()?
        };
        for to in addresses {
            message = message.to(to.parse().map_err(backend)?);
        }
        let mut body = notification.body.clone();
        for (name, value) in &notification.fields {
            body.push_str(&format!("\n{name}: {value}"));
        }
        self.transport
            .send(&message.body(body).map_err(backend)?)
            .map_err(backend)?;
        Ok(())
    }
}
fn backend(error: impl std::fmt::Display) -> Error {
    Error::Backend(error.to_string())
}
