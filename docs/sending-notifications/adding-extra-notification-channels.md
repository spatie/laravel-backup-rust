---
title: Adding extra notification channels
weight: 2
---

By default the package sends notifications via email or Slack. It's easy to add an extra notification channel such as Telegram or native mobile push notification, etc.

In the following example we're going to add the Pusher push notifications channel. Other notification drivers can be added in the same way.

### 1. Install the notification channel driver

Implement the framework's `NotificationChannel` trait using your chosen Pusher client. The driver receives a route and a `Notification`; send `notification.data["apns"]` as the APNs payload. PHP notification-channel packages cannot be loaded into a Rust application.

### 2. Creating your own custom notification

Let's say you want to be notified via Pusher push notifications when a backup fails. To make this happen you'll need to create your own `BackupHasFailedNotification` like the one below:

```rust
use spatie_backup::notifications::DefaultNotification as BaseNotification;
# use spatie_backup::{Result, notifications::NotificationFactory};
# use spatie_laravel_contracts::{Event, notifications::Notification};

struct BackupHasFailedNotification(BaseNotification);

impl NotificationFactory for BackupHasFailedNotification {
    fn make(&self, event: &Event) -> Result<Notification> {
        let mut message = self.0.make(event)?;
        message.data["apns"] = serde_json::json!({"aps": {
            "badge": 1,
            "sound": "fail",
            "alert": format!("The backup of {} to disk {} has failed",
                message.data["application_name"].as_str().unwrap_or_default(),
                message.data["disk_name"].as_str().unwrap_or_default())
        }});
        Ok(message)
    }
}
# let notification = BackupHasFailedNotification(BaseNotification { locale: "en".into(), application_name: "my application".into() });
# let event = Event { name: "BackupHasFailed".into(), payload: serde_json::json!({"disk_name": "s3", "error": "failure"}) };
# let message = notification.make(&event)?;
# assert_eq!(message.data["apns"]["aps"], serde_json::json!({"badge": 1, "sound": "fail", "alert": "The backup of my application to disk s3 has failed"}));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The event name is the lookup key; the Rust struct name does not need to match a base class name.

### 3. Register your custom notification in the config file

The last thing you need to do is replace the original notification with your custom one and enable its channels.

```rust
# use spatie_backup::{Result, notifications::{EventHandler, NotificationsConfig, DefaultNotification, NotificationFactory}};
# use spatie_laravel_contracts::{Event, notifications::{NotificationChannel, Notification}};
# use std::sync::{Arc, Mutex};
# struct BackupHasFailedNotification(DefaultNotification);
# impl NotificationFactory for BackupHasFailedNotification {
#     fn make(&self, event: &Event) -> Result<Notification> {
#         let mut message = self.0.make(event)?;
#         message.data["apns"] = serde_json::json!({"aps": {"badge": 1, "sound": "fail", "alert": format!("The backup of {} to disk {} has failed", message.data["application_name"].as_str().unwrap_or_default(), message.data["disk_name"].as_str().unwrap_or_default())}});
#         Ok(message)
#     }
# }
# struct PusherChannel(Arc<Mutex<Vec<Notification>>>);
# impl NotificationChannel for PusherChannel { fn send(&self, _route: &serde_json::Value, message: &Notification) -> spatie_laravel_contracts::Result<()> { self.0.lock().unwrap().push(message.clone()); Ok(()) } }
# let messages = Arc::new(Mutex::new(Vec::new()));
# let channel = Arc::new(PusherChannel(messages.clone()));
# let mut handler = EventHandler::new(NotificationsConfig::default());
# for name in ["mail", "slack", "pusher"] { handler.channels.insert(name.into(), channel.clone()); handler.config.routes.insert(name.into(), serde_json::json!({})); }
# let notification = BackupHasFailedNotification(DefaultNotification { locale: "en".into(), application_name: "my application".into() });
handler.notifications.insert("BackupHasFailed".into(), Arc::new(notification));
handler.config.notifications.insert("BackupHasFailed".into(), vec![
    "mail".into(), "slack".into(), "pusher".into(),
]);
# handler.notify(&Event { name: "BackupHasFailed".into(), payload: serde_json::json!({"disk_name": "s3", "error": "failure"}) })?;
# let messages = messages.lock().unwrap();
# assert_eq!(messages.len(), 3);
# assert!(messages.iter().all(|message| message.data["apns"]["aps"]["sound"] == "fail"));
# Ok::<(), Box<dyn std::error::Error>>(())
```
