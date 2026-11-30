---
title: Adding extra notification channels
weight: 2
---

Use Laravel's event listeners and its real notification/channel APIs. The package no longer defines a `NotificationChannel` interface or channel registry. Its built-in event map supports mail only; adding an arbitrary channel name there returns an error.

```rust
use spatie_backup::notifications::Event;

let app = laravel::Application::configure()
    .replace_env(laravel::config::Env::default())
    .with_events(|events, _| {
        events.listen(|event: laravel::event::Event<Event>| async move {
            if event.name == "BackupHasFailed" {
                tracing::error!(backup = ?event.payload["backup_name"], "Backup failed");
                // Send your application's Laravel notification here.
            }
        });
    })
    .create();
# drop(app);
```

The payload contains package event data, not mutable job state. Implement a Laravel notification for your chosen channel and its recipient contract in the application. Laravel 0.1.0 has a Slack notification channel, but the old backup-specific Slack/Discord/webhook routes are not carried forward. This example registers a real listener; it does not claim to deliver a Slack message.

For changes to the built-in mail content, implement the package's `NotificationFactory`, using `spatie_backup::notifications::{Event, Notification}`, and put it in `EventHandler.notifications` under the event name. That changes message content, not delivery infrastructure.
