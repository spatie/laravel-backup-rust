use clap::Parser;
use serde::Deserialize;
use spatie_backup::{
    Config, Result, Storage,
    commands::{BackupManager, Cli},
    notifications::EventHandler,
};
use spatie_laravel_standin::{
    cloud::{AmazonS3Builder, CloudDisk, GoogleCloudStorageBuilder, MicrosoftAzureBuilder},
    filesystem::LocalDisk,
    notifications::{MailChannel, WebhookChannel, WebhookKind},
};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct HostConfig {
    disks: BTreeMap<String, DiskConfig>,
    connections: BTreeMap<String, serde_json::Value>,
    backup_options: BTreeMap<String, BTreeMap<String, String>>,
    smtp: Option<SmtpConfig>,
    log_channels: BTreeMap<String, PathBuf>,
}
#[derive(Deserialize)]
#[serde(tag = "driver", rename_all = "lowercase", deny_unknown_fields)]
enum DiskConfig {
    Local { root: PathBuf },
    S3 { bucket: String },
    Azure { container: String },
    Gcs { bucket: String },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SmtpConfig {
    host: String,
    port: Option<u16>,
    username_env: Option<String>,
    password_env: Option<String>,
}
fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok((code, output)) => {
            println!("{output}");
            std::process::ExitCode::from(code)
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
fn run(mut cli: Cli) -> Result<(u8, String)> {
    if let spatie_backup::commands::BackupCommand::Run { options, .. } = &mut cli.command {
        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let signal = cancelled.clone();
        ctrlc::set_handler(move || signal.store(true, std::sync::atomic::Ordering::Relaxed))
            .map_err(backend)?;
        options.cancelled = Some(cancelled);
    }
    let mut config = if PathBuf::from("config/backup.json").exists() {
        serde_json::from_reader(std::fs::File::open("config/backup.json")?)?
    } else {
        Config::default()
    };
    if let Some(path) = cli.command.common_mut().config.take() {
        config = serde_json::from_reader(std::fs::File::open(path)?)?;
    }
    if let Ok(password) = std::env::var("BACKUP_ARCHIVE_PASSWORD") {
        config.backup.password = Some(password);
    }
    let host: HostConfig = if let Some(path) = std::env::var_os("BACKUP_HOST_CONFIG") {
        serde_json::from_reader(std::fs::File::open(path)?)?
    } else {
        HostConfig::default()
    };
    let mut storage = Storage::default();
    if host.disks.is_empty() {
        storage.add("local", LocalDisk::new("storage/app", None)?);
    }
    for (name, disk) in host.disks {
        match disk {
            DiskConfig::Local { root } => storage.add(name, LocalDisk::new(root, None)?),
            DiskConfig::S3 { bucket } => storage.add(
                name,
                CloudDisk::new(
                    Arc::new(
                        AmazonS3Builder::from_env()
                            .with_bucket_name(bucket)
                            .build()
                            .map_err(backend)?,
                    ),
                    None,
                )?,
            ),
            DiskConfig::Azure { container } => storage.add(
                name,
                CloudDisk::new(
                    Arc::new(
                        MicrosoftAzureBuilder::from_env()
                            .with_container_name(container)
                            .build()
                            .map_err(backend)?,
                    ),
                    None,
                )?,
            ),
            DiskConfig::Gcs { bucket } => storage.add(
                name,
                CloudDisk::new(
                    Arc::new(
                        GoogleCloudStorageBuilder::from_env()
                            .with_bucket_name(bucket)
                            .build()
                            .map_err(backend)?,
                    ),
                    None,
                )?,
            ),
        }
    }
    storage.backup_options = host.backup_options;
    let mut handler = EventHandler::new(config.notifications.clone());
    for (name, kind) in [
        ("slack", WebhookKind::Slack),
        ("discord", WebhookKind::Discord),
        ("webhook", WebhookKind::Json),
    ] {
        handler
            .channels
            .insert(name.into(), Arc::new(WebhookChannel::new(kind)?));
    }
    if let Some(smtp) = host.smtp {
        let mut transport = lettre::SmtpTransport::starttls_relay(&smtp.host).map_err(backend)?;
        if let Some(port) = smtp.port {
            transport = transport.port(port);
        }
        if let (Some(user), Some(password)) = (smtp.username_env, smtp.password_env) {
            transport =
                transport.credentials(lettre::transport::smtp::authentication::Credentials::new(
                    std::env::var(user).map_err(backend)?,
                    std::env::var(password).map_err(backend)?,
                ));
        }
        handler.channels.insert(
            "mail".into(),
            Arc::new(MailChannel {
                transport: transport.build(),
            }),
        );
    }
    let mut manager = BackupManager::new(config, storage);
    for (name, path) in host.log_channels {
        manager.reporters.insert(
            name,
            Box::new(spatie_laravel_standin::adapters::FileReporter { path }),
        );
    }
    manager.dumpers.connections = host.connections;
    manager.lifecycle = Arc::new(handler);
    manager.execute(&cli.command, chrono::Utc::now())
}
fn backend(error: impl std::fmt::Display) -> spatie_backup::Error {
    spatie_backup::Error::Backup(error.to_string())
}
