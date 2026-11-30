---
title: Sending notifications
weight: 1
---

The provider's default event handler dispatches real Laravel events and sends mail through `laravel::notification`. The package's notification implements Laravel's `Notification` and `ToMail`; each recipient implements `ReceivesMail`.

## Configuration

Choose the events that should send mail and configure the recipients in the backup section:

```rust
let mut config = spatie_backup::Config::default();
config.notifications.routes.insert("mail".into(), serde_json::json!({
    "to": ["backups@example.com", "operations@example.com"]
}));
config.notifications.locale = "en".into();
config.notifications.application_name = "My application (production)".into();
# assert_eq!(config.notifications.routes["mail"]["to"][0], "backups@example.com");
```

The default event map enables mail for `BackupHasFailed`, `BackupWasSuccessful`, `CleanupHasFailed`, `CleanupWasSuccessful`, `HealthyBackupWasFound` and `UnhealthyBackupWasFound`. Remove an entry or set its channel list to empty to stop sending for that event. `--disable-notifications` suppresses mail without suppressing Laravel events or mutable lifecycle hooks.

Configure the sender and mail transport in Laravel's `config.mail`, not the backup route. Laravel 0.1.0 has log and Resend transports, and optional SES support when the application enables the framework's `ses` feature. Its default log transport logs mail rather than delivering it to an inbox. SMTP is not supported upstream; the old package-owned SMTP adapter has been removed. Use a real delivery transport in production. Delivery errors propagate and can fail the command.

Built-in backup notifications currently support `mail` only. Unknown channel names fail explicitly. Use application listeners and Laravel notifications for Slack or another channel. No replacement notification/channel runtime is bundled.

The original 31 message catalogs remain package content because Laravel 0.1.0 has no localization API. Unknown locale/key pairs fall back to English. Mail is plain text and includes destination/error details; do not put secrets into custom exception messages.
