---
title: Customizing the notifiable
weight: 3
---

- Built-in recipients come from the typed `notifications.mail.to` list. JSON also accepts a single address.
- `notifications.mail.from` can override Laravel's default sender; the transport remains application-owned.

- For application-specific recipients or channels, listen to a type such as `spatie_backup::events::BackupHasFailed` in Laravel and send an application notification to a recipient implementing the framework contracts.
- For mail, that contract is `ReceivesMail`:

```rust
struct BackupOperator(String);

impl laravel::notification::ReceivesMail for BackupOperator {
    fn mail_address(&self) -> Option<laravel::mail::Address> {
        Some(laravel::mail::Address::new(&self.0))
    }
}
# use laravel::notification::ReceivesMail;
# assert_eq!(BackupOperator("operator@example.com".into()).mail_address().unwrap().email(), "operator@example.com");
```

- Keep recipient policy in Laravel listeners and notifications rather than a second notifiable interface.
- Remove the built-in event's mail entry when the listener replaces that delivery, so recipients do not receive two notifications.
- Install custom `NotificationFactory` values through the manager's container binding when only the package message content needs changing.
