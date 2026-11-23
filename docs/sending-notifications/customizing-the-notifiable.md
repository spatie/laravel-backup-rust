---
title: Customizing the notifiable
weight: 3
---

Notifications are sent to a notifiable. A notifiable provides configuration values that determine how notifications will be sent.

By default the package uses `NotificationsConfig` as its notifiable. This reads the config file. All mail notifications will be sent to the mail address specified in `notifications.routes.mail.to`.

If you use a channel that needs to get some extra information out of the notifiable you can easily implement your own notifiable.

Here's how that might look like:

```rust
use spatie_backup::notifications::Notifiable;
# use spatie_backup::{Result, notifications::NotificationsConfig};
# use spatie_laravel_contracts::Event;
# use serde_json::Value;

struct BackupNotifiable {
#     config: Value,
#     default: NotificationsConfig,
}

impl Notifiable for BackupNotifiable {
    fn route_notification_for(&self, channel: &str, event: &Event) -> Result<Value> {
        if channel == "another_notification_channel" {
            return Ok(self.config["notifications"]["another_notification_channel"]["property"].clone());
        }
        self.default.route_notification_for(channel, event)
    }
}
# let notifiable = BackupNotifiable { config: serde_json::json!({"notifications": {"another_notification_channel": {"property": "channel route"}}}), default: NotificationsConfig::default() };
# let event = Event { name: "BackupHasFailed".into(), payload: serde_json::json!({}) };
# assert_eq!(notifiable.route_notification_for("another_notification_channel", &event)?, "channel route");
# assert_eq!(notifiable.route_notification_for("mail", &event)?["to"], "your@example.com");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Don't forget to register the notifiable on the event handler:

```rust
# use spatie_backup::{Result, notifications::{EventHandler, NotificationsConfig, Notifiable}};
# use spatie_laravel_contracts::Event;
# use serde_json::Value;
# use std::sync::Arc;
# struct BackupNotifiable;
# impl Notifiable for BackupNotifiable { fn route_notification_for(&self, channel: &str, event: &Event) -> Result<Value> { NotificationsConfig::default().route_notification_for(channel, event) } }
# let mut handler = EventHandler::new(NotificationsConfig::default());
# let notifiable = BackupNotifiable;
handler.notifiable = Some(Arc::new(notifiable));
# let event = Event { name: "BackupHasFailed".into(), payload: serde_json::json!({}) };
# assert_eq!(handler.notifiable.as_ref().unwrap().route_notification_for("mail", &event)?["to"], "your@example.com");
# Ok::<(), Box<dyn std::error::Error>>(())
```
