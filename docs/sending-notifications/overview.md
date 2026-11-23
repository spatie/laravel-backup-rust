---
title: Sending notifications
weight: 1
---

The package uses the host's native notifications to let you know that your backups are ok, or not. Out of the box it can send notifications via mail, Slack, Discord, and a generic webhook channel (useful for Mattermost, Microsoft Teams, or custom integrations).

## Configuration

This is the portion of the configuration that will determine when and how notifications will be sent.

```rust
# use spatie_backup::Config;
# use std::collections::BTreeMap;
# let mut config = Config::default();
// You can get notified when specific events occur. Out of the box you can use mail and Slack.
config.notifications.notifications = BTreeMap::from([
    ("BackupHasFailed".into(), vec!["mail".into()]),
    ("UnhealthyBackupWasFound".into(), vec!["mail".into()]),
    ("CleanupHasFailed".into(), vec!["mail".into()]),
    ("BackupWasSuccessful".into(), vec!["mail".into()]),
    ("HealthyBackupWasFound".into(), vec!["mail".into()]),
    ("CleanupWasSuccessful".into(), vec!["mail".into()]),
]);
config.notifications.routes = BTreeMap::from([
    ("mail".into(), serde_json::json!({
        "to": "your@example.com",
        "from": format!("{} <{}>",
            std::env::var("MAIL_FROM_NAME").unwrap_or_else(|_| "Example".into()),
            std::env::var("MAIL_FROM_ADDRESS").unwrap_or_else(|_| "hello@example.com".into())),
    })),
    ("slack".into(), serde_json::json!({
        "url": "",
        // If this is set to null the default channel of the webhook will be used.
        "channel": null,
        "username": null,
        "icon_emoji": null,
    })),
    ("discord".into(), serde_json::json!({
        "url": "",
        // If this is an empty string, the name field on the webhook will be used.
        "username": "",
        // If this is an empty string, the avatar on the webhook will be used.
        "avatar_url": "",
    })),
    // A generic webhook channel that POSTs JSON to a URL.
    // Useful for Mattermost, Microsoft Teams, or custom integrations.
    ("webhook".into(), serde_json::json!({"url": ""})),
]);
# config.validate()?;
# assert_eq!(config.notifications.notifications["BackupHasFailed"], ["mail"]);
# assert_eq!(config.notifications.routes["discord"]["username"], "");
# Ok::<(), Box<dyn std::error::Error>>(())
```

The standalone host registers Slack, Discord and generic webhook transports. Add an `smtp` entry to `BACKUP_HOST_CONFIG` to register mail:

```json
{
  "smtp": {
    "host": "smtp.example.com", "port": 587,
    "username_env": "SMTP_USERNAME", "password_env": "SMTP_PASSWORD"
  }
}
```

Mail uses STARTTLS. Recipient routes accept one address or an array of addresses. Embedded hosts can register their own `MailChannel` with a different SMTP transport. Unknown channels and non-successful webhook responses return errors rather than silently dropping notifications.
