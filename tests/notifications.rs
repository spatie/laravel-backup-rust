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
            .event("BackupWasSuccessful", json!({"disk_name": "local"}))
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
        .event_without_notifications("BackupWasSuccessful", json!({}))
        .await
        .unwrap();
    fake.assert_dispatched::<Event>();
    mail.assert_nothing_sent();
    handler
        .config
        .notifications
        .insert("BackupWasSuccessful".into(), vec!["smtp".into()]);
    let error = handler
        .event("BackupWasSuccessful", json!({}))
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
