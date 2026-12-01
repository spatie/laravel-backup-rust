---
title: Monitoring the health of all backups
weight: 1
---

- Monitor backup age, storage consumption and destination reachability.
- Use a separate monitoring host when possible, so a failed application cannot also silence its monitor.
- Register the [service provider](../installation-and-setup.md) and configure disks that can read each application's backup directory.
- Each monitor's `name` must match the originating application's `backup.name`.

```rust
use spatie_backup::{Config, config::MonitoredBackupConfig};
use std::collections::BTreeMap;

let mut config = Config::default();
config.monitor_backups = vec![MonitoredBackupConfig {
    name: "invoices".into(),
    disks: vec!["backups".into()],
    health_checks: BTreeMap::from([
        ("MaximumAgeInDays".into(), 1.5),
        ("MaximumStorageInMegabytes".into(), 5000.0),
    ]),
}];
# config.validate()?;
# assert_eq!(config.monitor_backups[0].name, "invoices");
# Ok::<(), spatie_backup::Error>(())
```

- `MaximumAgeInDays` fails for empty destinations and when the latest backup's age reaches the configured number of days. Fractional days are supported.
- `MaximumStorageInMegabytes` fails when total size exceeds the configured binary-megabyte limit (1 MiB = 1,048,576 bytes). Equality passes.
- Remove a rule to disable it. Unknown rule names fail explicitly. See [custom health checks](creating-your-custom-health-check.md) to register another rule.
- Inventories are immutable snapshots. A fresh monitor run reads the disks again.

## Run and schedule

- `backup:list` prints destination statuses as JSON without notifications.
- `backup:monitor` emits healthy or unhealthy events and sends configured notifications. Any unhealthy destination produces an unsuccessful exit code.
- An unreachable disk appears as `reachable = false` with an `IsReachable` failure.

```sh
cargo run -- backup:list
cargo run -- backup:monitor
```

- Schedule monitoring in the application and run Laravel's `schedule:run` every minute:

```rust
let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(spatie_backup::service_provider()); })
    .with_schedule(|schedule, _| {
        schedule.command("backup:monitor").daily_at("03:00");
    })
    .create();
# drop(app);
```

- Configure delivery channels and recipients in the [notification guide](../sending-notifications/overview.md).
