---
title: Customizing the notifiable
weight: 3
---

The old package-specific `Notifiable` interface has been removed. Built-in mail recipients come from `notifications.routes.mail.to`, as one address or an array of addresses. Sender and transport settings belong to Laravel's mail configuration.

For application-specific recipients or channels, listen to `spatie_backup::notifications::Event` in Laravel and send an application notification to a recipient implementing the real framework contracts. For mail, that contract is `ReceivesMail`:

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

There is no `handler.notifiable` override. Keep routing and channel-specific application policy in real Laravel listeners and notifications. Remove the built-in event's mail entry when the listener replaces that delivery, so recipients do not receive two notifications.
