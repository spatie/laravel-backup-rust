use crate::{
    Config, RunOptions,
    commands::{BackupCommand, BackupManager, CommonOptions},
};
use laravel::{
    console::{Console, clap},
    container::Inject,
    foundation::ServiceProvider,
};
use spatie_package_tools::Package;
use tokio::sync::Mutex;

/// Installs the backup config section, manager, and four Laravel console commands.
pub fn service_provider() -> impl ServiceProvider {
    Package::<Config>::new("backup")
        .config(|config, env| {
            let mut backup = Config::default();
            backup.backup.name = env.get("APP_NAME").unwrap_or(backup.backup.name);
            backup.monitor_backups[0].name = backup.backup.name.clone();
            backup.backup.password = env.get("BACKUP_ARCHIVE_PASSWORD");
            config.set(backup);
        })
        .register(|app| {
            app.bind(async |_| Ok(Mutex::new(BackupManager::from_framework()?)));
        })
        .command::<Run>()
        .command::<Clean>()
        .command::<Monitor>()
        .command::<List>()
}

#[derive(clap::Parser)]
#[command(name = "backup:run", about = "Back up application files and databases")]
struct Run {
    #[command(flatten)]
    options: RunOptions,
    #[command(flatten)]
    common: CommonOptions,
}

#[laravel::console::command]
impl Run {
    async fn handle(
        mut self,
        console: &mut Console,
        manager: Inject<Mutex<BackupManager>>,
    ) -> laravel::Result<u8> {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let signals = vec![laravel::console::Signal::Interrupt];
        #[cfg(unix)]
        let signals = {
            let mut signals = signals;
            signals.push(laravel::console::Signal::Terminate);
            signals
        };
        console.trap(signals, move |_| stop.store(true, Ordering::Relaxed))?;
        self.options.cancelled = Some(cancelled);
        execute(
            manager,
            console,
            BackupCommand::Run {
                options: self.options,
                common: self.common,
            },
        )
        .await
    }
}

#[derive(clap::Parser)]
#[command(
    name = "backup:clean",
    about = "Remove backups outside the retention policy"
)]
struct Clean {
    #[command(flatten)]
    common: CommonOptions,
}
#[laravel::console::command]
impl Clean {
    async fn handle(
        self,
        console: &mut Console,
        manager: Inject<Mutex<BackupManager>>,
    ) -> laravel::Result<u8> {
        execute(
            manager,
            console,
            BackupCommand::Clean {
                common: self.common,
            },
        )
        .await
    }
}

#[derive(clap::Parser)]
#[command(name = "backup:monitor", about = "Check backup health")]
struct Monitor {
    #[command(flatten)]
    common: CommonOptions,
}
#[laravel::console::command]
impl Monitor {
    async fn handle(
        self,
        console: &mut Console,
        manager: Inject<Mutex<BackupManager>>,
    ) -> laravel::Result<u8> {
        execute(
            manager,
            console,
            BackupCommand::Monitor {
                common: self.common,
            },
        )
        .await
    }
}

#[derive(clap::Parser)]
#[command(
    name = "backup:list",
    about = "List backup destinations and their health"
)]
struct List {
    #[command(flatten)]
    common: CommonOptions,
}
#[laravel::console::command]
impl List {
    async fn handle(
        self,
        console: &mut Console,
        manager: Inject<Mutex<BackupManager>>,
    ) -> laravel::Result<u8> {
        execute(
            manager,
            console,
            BackupCommand::List {
                common: self.common,
            },
        )
        .await
    }
}

async fn execute(
    manager: Inject<Mutex<BackupManager>>,
    console: &mut Console,
    command: BackupCommand,
) -> laravel::Result<u8> {
    let now = std::time::SystemTime::try_from(laravel::now().timestamp())?;
    // Keep backup work off the scheduler's nested poll stack without detaching it on cancellation.
    let work = async move { manager.lock().await.execute(&command, now.into()).await };
    let task = laravel::task::spawn(work);
    let (code, output) = tokio_util::task::AbortOnDropHandle::new(task).await??;
    console.line(output);
    Ok(code)
}
