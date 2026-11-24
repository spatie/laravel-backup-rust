use serde_json::json;
use spatie_backup::{
    Lifecycle,
    notifications::{DefaultNotification, EventHandler, NotificationFactory},
};
use spatie_laravel_contracts::{Event, notifications::NotificationChannel};
use spatie_laravel_standin::notifications::{MailChannel, WebhookChannel, WebhookKind};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::Arc,
    time::Duration,
};

#[test]
fn webhook_channels_send_localized_payloads_and_propagate_http_failure() {
    for (name, kind) in [
        ("webhook", WebhookKind::Json),
        ("slack", WebhookKind::Slack),
        ("discord", WebhookKind::Discord),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let mut bodies = Vec::new();
            for status in [
                "200 OK",
                "500 Internal Server Error",
                "302 Found",
                "307 Temporary Redirect",
            ] {
                let (stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let mut reader = BufReader::new(stream);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some((key, value)) = line.split_once(':')
                        && key.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                bodies.push(serde_json::from_slice::<serde_json::Value>(&body).unwrap());
                write!(
                    reader.get_mut(),
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
            bodies
        });
        let mut handler = EventHandler::new(Default::default());
        handler.config.locale = "nl".into();
        handler.config.application_name = "My application".into();
        handler
            .config
            .notifications
            .insert("BackupWasSuccessful".into(), vec![name.into()]);
        handler.notifiable = Some(Arc::new(
            spatie_backup::notifications::NotificationsConfig {
                routes: std::collections::BTreeMap::from([(
                    name.into(),
                    json!({"url": format!("http://{address}/route-secret"), "username": "backup-bot"}),
                )]),
                ..Default::default()
            },
        ));
        handler
            .channels
            .insert(name.into(), Arc::new(WebhookChannel::new(kind).unwrap()));
        let payload = json!({"disk_name": "s3", "backup_name": "application", "backup_summary": {"count": 3, "size": 4096, "newest": {"size_in_bytes": 1024, "date": "2026-11-23T12:00:00Z"}, "oldest": {"date": "2026-11-21T12:00:00Z"}}});
        handler
            .event("BackupWasSuccessful", payload.clone())
            .unwrap();
        for _ in 0..3 {
            let error = handler
                .event("BackupWasSuccessful", payload.clone())
                .unwrap_err();
            assert!(!error.to_string().contains("route-secret"), "{error}");
        }
        let bodies = server.join().unwrap();
        if name == "webhook" {
            assert_eq!(bodies[0]["type"], "backup_successful");
            assert_eq!(bodies[0]["disk_name"], "s3");
        } else {
            assert_eq!(bodies[0]["username"], "backup-bot");
            assert!(bodies[0].to_string().contains("My application"));
            let fields = if name == "slack" {
                &bodies[0]["attachments"][0]["fields"]
            } else {
                &bodies[0]["embeds"][0]["fields"]
            };
            assert_eq!(fields.as_array().unwrap().len(), 8);
            assert_eq!(fields[3]["value"], "1.00 KB");
            assert_eq!(fields[4]["value"], "3");
        }
    }
}

#[test]
fn webhook_transport_failures_do_not_expose_access_tokens_in_the_url() {
    let channel = WebhookChannel::new(WebhookKind::Json).unwrap();
    let notification = DefaultNotification {
        locale: "en".into(),
        application_name: "My application".into(),
    }
    .make(&Event {
        name: "BackupWasSuccessful".into(),
        payload: json!({}),
    })
    .unwrap();
    let error = channel
        .send(
            &json!({"url": "http://127.0.0.1:0/route-secret"}),
            &notification,
        )
        .unwrap_err();
    assert!(!error.to_string().contains("route-secret"), "{error}");
}

#[test]
fn mail_reaches_an_smtp_server_with_subject_recipients_and_body() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut reader = BufReader::new(stream);
        reader
            .get_mut()
            .write_all(b"220 localhost ESMTP\r\n")
            .unwrap();
        let mut transcript = String::new();
        let mut data = false;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            transcript.push_str(&line);
            let response = if data && line != ".\r\n" {
                continue;
            } else if data {
                data = false;
                "250 queued\r\n"
            } else if line.starts_with("EHLO") {
                "250 localhost\r\n"
            } else if line.starts_with("DATA") {
                data = true;
                "354 send message\r\n"
            } else if line.starts_with("QUIT") {
                reader.get_mut().write_all(b"221 bye\r\n").unwrap();
                break;
            } else {
                "250 ok\r\n"
            };
            reader.get_mut().write_all(response.as_bytes()).unwrap();
        }
        transcript
    });
    let notification = DefaultNotification {
        locale: "en".into(),
        application_name: "My application".into(),
    }
    .make(&Event {
        name: "BackupHasFailed".into(),
        payload: json!({"disk_name": "local", "error": "disk is full"}),
    })
    .unwrap();
    let channel = MailChannel {
        transport: lettre::SmtpTransport::builder_dangerous("127.0.0.1")
            .port(port)
            .timeout(Some(Duration::from_secs(10)))
            .build(),
    };
    channel
        .send(
            &json!({"from": "backup@example.com", "to": ["one@example.com", "two@example.com"]}),
            &notification,
        )
        .unwrap();
    drop(channel);
    let message = server.join().unwrap();
    assert!(message.contains("RCPT TO:<one@example.com>"));
    assert!(message.contains("RCPT TO:<two@example.com>"));
    assert!(message.contains("Subject:"));
    assert!(message.contains("disk is full"));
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
