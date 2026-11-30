fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = spatie_backup::Config::default();
    config.backup.name = std::env::var("APP_NAME").unwrap_or(config.backup.name);
    config.monitor_backups[0].name = config.backup.name.clone();
    config.notifications.application_name = format!(
        "{} ({})",
        std::env::var("APP_NAME").unwrap_or_else(|_| "Laravel".into()),
        std::env::var("APP_ENV").unwrap_or_else(|_| "production".into())
    );
    config.backup.source.databases =
        vec![std::env::var("DB_CONNECTION").unwrap_or_else(|_| "postgres".into())];
    config.backup.password = std::env::var("BACKUP_ARCHIVE_PASSWORD").ok();
    serde_json::to_writer_pretty(std::io::stdout(), &config)?;
    Ok(())
}
