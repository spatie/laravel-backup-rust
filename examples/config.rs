//! Print the environment-backed package configuration as JSON.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = laravel::Application::configure()
        .with_providers(|providers| {
            providers.add(spatie_backup::service_provider());
        })
        .create();
    serde_json::to_writer_pretty(
        std::io::stdout(),
        app.config().section::<spatie_backup::Config>(),
    )?;
    Ok(())
}
