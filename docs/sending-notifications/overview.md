---
title: Sending notifications
weight: 1
---

- The provider's event handler dispatches Laravel events and sends through `laravel::notification`.
- The built-in channels are `mail`, `slack`, `discord` and `webhook`. Discord and webhook implement native `#[notification::channel]` contracts, including Laravel's queued delivery jobs.

## Configuration

- Choose channels for each event and configure typed routes in the backup section:

```rust
let mut config = spatie_backup::Config::default();
config.notifications.mail.to = vec!["backups@example.com".into(), "operations@example.com".into()];
config.notifications.webhook.url = "https://hooks.example.com/backups".into();
config.notifications.notifications.insert("BackupHasFailed".into(), vec!["mail".into(), "webhook".into()]);
config.notifications.locale = "en".into();
config.notifications.application_name = Some("My application (production)".into());
config.backup.timezone = "Europe/Rome".into();
# assert_eq!(config.notifications.mail.to[0], "backups@example.com");
```

- The default event map enables mail for `BackupHasFailed`, `BackupWasSuccessful`, `CleanupHasFailed`, `CleanupWasSuccessful`, `HealthyBackupWasFound` and `UnhealthyBackupWasFound`.
- Leave `application_name` as `None` to use the final Laravel application name and environment. An explicit `Some(...)` label always wins, including an empty string.
- Remove an entry or set its channel list to empty to stop sending for that event. `--disable-notifications` suppresses every channel without suppressing Laravel events or mutable lifecycle hooks.

- Configure the mail transport in Laravel's `config.mail`. Its sender is the default, or set `notifications.mail.from` to a `MailSender` for backup-specific mail. JSON accepts `mail.to` as either a single address or an array.
- Laravel's log transport does not deliver to an inbox. Configure a delivery transport supported by your Laravel Rust version for production notifications. Delivery errors propagate and can fail the command.

- Slack uses `.slack.webhook_url`, or `.slack.channel` with Laravel's `SLACK_BOT_TOKEN` for bot delivery. Its optional `.username` and `.icon` customize message appearance. Incoming webhooks use the channel selected when the webhook was created.
- Discord uses `.discord.webhook_url`, optional `.username` and `.avatar_url`. Embeds include status color, title, body and destination fields. Individual strings and field counts are limited to Discord's bounds.
- Generic webhooks POST the notification's JSON data to `.webhook.url`. It contains the event type, application/disk/backup names and failure details when applicable.
- Empty webhook URLs skip that channel. Unknown channel names fail explicitly. Keep webhook URLs secret; the typed route configs redact them from Debug output.
- Replace message content with an `EventHandler.notifications` factory. For different recipients or custom native notifications, use an application event listener and remove the corresponding built-in channel to avoid duplicate delivery.

- Choose from 31 bundled message catalogs with `notifications.locale`. Unknown locale/key pairs fall back to English.
- Newest and oldest backup dates use `backup.timezone`, formatted as `YYYY/MM/DD HH:MM:SS`.
- Mail is plain text and includes destination/error details; do not put secrets into custom exception messages.
