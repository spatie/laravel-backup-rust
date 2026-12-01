//! Standalone Laravel console entry point for backup commands.

fn main() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let backup = std::env::var_os("BACKUP_CONFIG")
        .map(|path| -> spatie_backup::Result<spatie_backup::Config> {
            Ok(serde_json::from_reader(std::fs::File::open(path)?)?)
        })
        .transpose()?;
    Ok(laravel::Application::configure()
        .with_providers(|providers| {
            providers.add(spatie_backup::service_provider());
        })
        .with_config(move |config, _| {
            if let Some(backup) = backup {
                config.set(backup);
            }
        })
        .run())
}
