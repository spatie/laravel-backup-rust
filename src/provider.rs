use crate::{
    commands::{BackupManager, Cli},
    invalid,
};
use clap::Parser;
use spatie_laravel_contracts::{
    Command, CommandOutput, Runtime, ServiceProvider, instance, resolve,
};
use std::sync::{Arc, Mutex};

/// Bind a configured manager before registering the provider when supplying custom disks/hooks.
pub struct BackupServiceProvider;
impl ServiceProvider for BackupServiceProvider {
    fn register(&self, runtime: &mut dyn Runtime) -> spatie_laravel_contracts::Result<()> {
        runtime
            .config_mut()
            .defaults("backup", serde_json::to_value(crate::Config::default())?)?;
        if resolve::<Mutex<BackupManager>>(runtime.container()).is_err() {
            let config =
                serde_json::from_value(runtime.config().get("backup").ok_or_else(|| {
                    spatie_laravel_contracts::Error::Invalid("backup configuration missing".into())
                })?)?;
            instance(
                runtime.container_mut(),
                Mutex::new(BackupManager::new(config, crate::Storage::default())),
            )?;
        }
        for name in [
            "backup:run",
            "backup:clean",
            "backup:monitor",
            "backup:list",
        ] {
            runtime
                .commands_mut()
                .register(Arc::new(RegisteredCommand(name)))?;
        }
        Ok(())
    }
}
struct RegisteredCommand(&'static str);
impl Command for RegisteredCommand {
    fn name(&self) -> &'static str {
        self.0
    }
    fn run(
        &self,
        runtime: &dyn Runtime,
        args: &[String],
    ) -> spatie_laravel_contracts::Result<CommandOutput> {
        let cli = Cli::try_parse_from(
            std::iter::once("backup")
                .chain(std::iter::once(self.0))
                .chain(args.iter().map(String::as_str)),
        )
        .map_err(|error| spatie_laravel_contracts::Error::Invalid(error.to_string()))?;
        let manager = resolve::<Mutex<BackupManager>>(runtime.container())?;
        let output = manager
            .lock()
            .map_err(|_| {
                spatie_laravel_contracts::Error::Backend(
                    invalid("backup manager lock poisoned").to_string(),
                )
            })?
            .execute(&cli.command, chrono::Utc::now());
        match output {
            Ok((exit_code, stdout)) => Ok(CommandOutput { exit_code, stdout }),
            Err(error) => Ok(CommandOutput {
                exit_code: 1,
                stdout: error.to_string(),
            }),
        }
    }
}
