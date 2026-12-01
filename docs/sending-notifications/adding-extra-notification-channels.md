---
title: Adding extra notification channels
weight: 2
---

- Use Laravel's event listeners and notification/channel APIs. The built-in event map supports mail, Slack, Discord and generic webhooks.
- For a different channel or recipient, listen to the typed event and send an application notification:

```rust
use spatie_backup::events::BackupHasFailed;

let app = laravel::Application::configure()
    .replace_env(laravel::config::Env::default())
    .with_events(|events, _| {
        events.listen(|event: laravel::event::Event<BackupHasFailed>| async move {
            tracing::error!(backup = ?event.backup_name, error = %event.error, "Backup failed");
            // Send your application's Laravel notification here.
        });
    })
    .create();
# drop(app);
```

- The event contains observational data, not mutable job state. Implement a Laravel notification for your chosen channel and its recipient contract in the application.
- This example registers a listener; it does not deliver a message. Remove the corresponding built-in channel when your listener replaces its delivery.

- For changes to built-in message content, implement `NotificationFactory`, using `spatie_backup::notifications::{Event, Notification}`, and put it in `EventHandler.notifications` under the event name.
- Install the handler through a manager binding as shown in [installation](../installation-and-setup.md). This changes message content on every configured channel, not delivery infrastructure.
