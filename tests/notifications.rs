//! Notification content, native delivery channels and typed framework events.

use serde_json::json;
use spatie_backup::{
    Lifecycle,
    notifications::{DefaultNotification, Event, EventHandler, NotificationFactory},
};
use std::sync::{Arc, Mutex};
mod common;

#[tokio::test]
async fn real_dispatcher_runs_listeners_and_real_notification_pipeline_delivers_log_mail() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let listener = seen.clone();
    let app = laravel::Application::configure()
        .replace_env(laravel::config::Env::default())
        .with_events(move |events, _| {
            events.listen(move |event: laravel::event::Event<Event>| {
                let listener = listener.clone();
                async move {
                    listener.lock().unwrap().push(event.name.clone());
                }
            });
        })
        .create();
    app.scope(async || {
        let handler = EventHandler::new(Default::default());
        handler
            .event(
                "BackupWasSuccessful",
                json!({"disk_name": "local", "backup_name": "app", "backup_summary": {}}),
            )
            .await
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), ["BackupWasSuccessful"]);
        // Framework-provided mail capture additionally verifies rendered routing and contents.
        let mail = laravel::mail::fake();
        handler
            .event(
                "BackupHasFailed",
                json!({"disk_name": "local", "error": "disk is full"}),
            )
            .await
            .unwrap();
        mail.assert_sent_times::<laravel::mail::Message>(1);
        let sent = mail.sent::<laravel::mail::Message>();
        assert!(sent[0].text().unwrap().contains("disk is full"));
        assert_eq!(sent[0].to()[0].email(), "your@example.com");
    })
    .await;
}

#[laravel::test(app = common::app)]
async fn notification_suppression_keeps_real_events_and_unsupported_channels_fail() {
    let fake = laravel::event::fake();
    let mail = laravel::mail::fake();
    let mut handler = EventHandler::new(Default::default());
    handler
        .event_without_notifications(
            "BackupWasSuccessful",
            json!({"disk_name": "local", "backup_name": "app", "backup_summary": {}}),
        )
        .await
        .unwrap();
    fake.assert_dispatched::<Event>();
    mail.assert_nothing_sent();
    handler
        .config
        .notifications
        .insert("BackupWasSuccessful".into(), vec!["smtp".into()]);
    let error = handler
        .event(
            "BackupWasSuccessful",
            json!({"disk_name": "local", "backup_name": "app", "backup_summary": {}}),
        )
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported backup notification channel `smtp`")
    );
}

#[tokio::test]
async fn real_mail_transport_errors_propagate() {
    let app = laravel::Application::configure()
        .replace_env(laravel::config::Env::default())
        .with_config(|config, _| {
            config.mail.default = "resend".into();
        })
        .create();
    app.scope(async || {
        let handler = EventHandler::new(Default::default());
        assert!(
            handler
                .event("BackupHasFailed", json!({"error": "failed"}))
                .await
                .is_err()
        );
    })
    .await;
}

#[test]
fn all_bundled_locales_render_all_six_notification_types() {
    let locales: serde_json::Value =
        serde_json::from_str(include_str!("../src/translations.json")).unwrap();
    assert_eq!(locales.as_object().unwrap().len(), 31);
    for locale in locales.as_object().unwrap().keys() {
        for name in [
            "BackupWasSuccessful",
            "BackupHasFailed",
            "CleanupWasSuccessful",
            "CleanupHasFailed",
            "HealthyBackupWasFound",
            "UnhealthyBackupWasFound",
        ] {
            let notification = DefaultNotification {
                locale: locale.clone(),
                application_name: "My application".into(),
                timezone: chrono_tz::UTC,
            }
            .make(&Event {
                name: name.into(),
                payload: json!({"disk_name": "local"}),
            })
            .unwrap();
            assert!(!notification.subject.is_empty());
            assert!(!notification.body.contains(":application_name"));
            assert!(!notification.body.contains(":disk_name"));
        }
    }
}

// Ported from PHP Notifications/EventHandlerTest and Discord/DiscordMessageTest.
#[laravel::test(app = common::app)]
async fn configured_channels_use_native_notifications_and_http_with_custom_content() {
    use laravel::http::client;
    use spatie_backup::notifications::{MailSender, Notification};

    struct Custom;
    impl NotificationFactory for Custom {
        fn make(&self, event: &Event) -> spatie_backup::Result<Notification> {
            let mut notification = DefaultNotification {
                locale: "en".into(),
                application_name: "My app".into(),
                timezone: chrono_tz::UTC,
            }
            .make(event)?;
            notification.subject = "Custom subject".into();
            notification.title = "é".repeat(300);
            notification.body = "界".repeat(4200);
            notification.fields = (0..30)
                .map(|_| ("ø".repeat(270), "ß".repeat(1100)))
                .collect();
            notification.data = json!({"custom": "payload"});
            Ok(notification)
        }
    }
    let http = client::fake().with("*", client::response().status(204));
    let mail = laravel::mail::fake();
    let mut handler = EventHandler::new(Default::default());
    handler.config.notifications.insert(
        "BackupHasFailed".into(),
        vec![
            "mail".into(),
            "slack".into(),
            "discord".into(),
            "webhook".into(),
        ],
    );
    handler.config.mail.to = vec!["one@example.com".into(), "two@example.com".into()];
    handler.config.mail.from = Some(MailSender {
        address: "backup@example.com".into(),
        name: "Backup operator".into(),
    });
    handler.config.slack.webhook_url = "https://slack.example.test/secret".into();
    handler.config.slack.username = Some("Backups".into());
    handler.config.slack.icon = Some(":floppy_disk:".into());
    handler.config.discord.webhook_url = "https://discord.example.test/secret".into();
    handler.config.discord.username = "Backup bot".into();
    handler.config.discord.avatar_url = "https://example.test/avatar.png".into();
    handler.config.webhook.url = "https://hooks.example.test/secret".into();
    handler
        .notifications
        .insert("BackupHasFailed".into(), Arc::new(Custom));
    handler
        .event("BackupHasFailed", json!({"error": "disk full"}))
        .await
        .unwrap();

    let sent = mail.sent::<laravel::mail::Message>();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].subject(), "Custom subject");
    assert_eq!(sent[0].from().email(), "backup@example.com");
    assert_eq!(sent[1].to()[0].email(), "two@example.com");
    http.assert_sent_count(3);
    http.assert_sent(|request| {
        request.url() == "https://slack.example.test/secret"
            && request.json::<serde_json::Value>().unwrap()["username"] == "Backups"
    });
    http.assert_sent(|request| {
        request.url() == "https://hooks.example.test/secret"
            && request.json::<serde_json::Value>().unwrap() == json!({"custom": "payload"})
    });
    let requests = http.recorded();
    let discord = requests
        .iter()
        .find(|(request, _)| request.url() == "https://discord.example.test/secret")
        .unwrap()
        .0
        .json::<serde_json::Value>()
        .unwrap();
    assert_eq!(discord["username"], "Backup bot");
    assert_eq!(discord["avatar_url"], "https://example.test/avatar.png");
    let embed = &discord["embeds"][0];
    assert_eq!(embed["title"].as_str().unwrap().chars().count(), 256);
    assert_eq!(embed["description"].as_str().unwrap().chars().count(), 4096);
    assert_eq!(embed["fields"].as_array().unwrap().len(), 25);
    assert_eq!(
        embed["fields"][0]["name"].as_str().unwrap().chars().count(),
        256
    );
    assert_eq!(
        embed["fields"][0]["value"]
            .as_str()
            .unwrap()
            .chars()
            .count(),
        1024
    );
}

#[laravel::test(app = common::app)]
async fn empty_webhooks_skip_delivery_and_http_failures_propagate() {
    use laravel::http::client;
    let http = client::fake().with("*", client::response().status(503));
    let mut handler = EventHandler::new(Default::default());
    handler.config.notifications.insert(
        "BackupHasFailed".into(),
        vec!["webhook".into(), "discord".into(), "slack".into()],
    );
    handler
        .event("BackupHasFailed", json!({"error": "failed"}))
        .await
        .unwrap();
    http.assert_sent_count(0);
    handler.config.webhook.url = "https://example.test/hooks".into();
    assert!(
        handler
            .event("BackupHasFailed", json!({"error": "failed"}))
            .await
            .is_err()
    );
    http.assert_sent_count(1);
}

#[test]
fn mail_routes_accept_single_or_multiple_addresses_and_reject_invalid_config_types() {
    use spatie_backup::notifications::NotificationsConfig;
    for to in [
        json!("one@example.com"),
        json!(["one@example.com", "two@example.com"]),
    ] {
        let config: NotificationsConfig =
            serde_json::from_value(json!({"mail": {"to": to}})).unwrap();
        assert_eq!(config.mail.to[0], "one@example.com");
    }
    assert!(serde_json::from_value::<NotificationsConfig>(json!({"mail": {"to": [123]}})).is_err());
}

// PHP Notifications/BaseNotificationTest: winter noon UTC is 13:00 in Europe/Rome.
#[laravel::test(app = common::app)]
async fn alternate_configuration_formats_notification_dates_in_its_timezone() {
    let mut config = spatie_backup::Config::default();
    config.backup.timezone = "Europe/Rome".into();
    let handler = EventHandler::new(Default::default());
    let configured = handler.with_config(&config).unwrap().unwrap();
    let mail = laravel::mail::fake();
    configured
        .event(
            "BackupWasSuccessful",
            json!({
                "disk_name": "local", "backup_name": "app",
                "backup_summary": { "count": 1, "size": 10,
                    "newest": {"date": "2024-01-15T12:00:00Z", "size_in_bytes": 10},
                    "oldest": {"date": "2024-01-15T12:00:00Z", "size_in_bytes": 10}
                }
            }),
        )
        .await
        .unwrap();
    let sent = mail.sent::<laravel::mail::Message>();
    let text = sent[0].text().unwrap();
    assert!(text.contains("2024/01/15 13:00:00"), "{text}");
    assert!(!text.contains("12:00:00"), "{text}");
}
