---
title: Monitoring the health of all backups
weight: 1
---

The package can check the health of backups for every application where it is installed. A backup is considered unhealthy if the date of the latest backup is too far in the past to be useful or if the amount of storage space required for all backups is not available.

## Installation

We recommend setting up a separate installation to do the monitoring, preferably on a separate server. This ensures you will be notified of unhealthy backups even if one of the applications you are monitoring is broken.

We also recommend to use a central storage disk, like s3, for your backups when using the monitoring. You can still use monitoring for local disks but you'll have to add the monitoring to the app which runs the backups.

To install the monitor follow the regular [installation instructions](../installation-and-setup.md).
Instead of scheduling the `backup:run` and `backup:clean` commands, you should schedule the monitor command.

```rust
use spatie_laravel_contracts::scheduling::{ScheduledCommand, Scheduler};
# use spatie_laravel_standin::scheduling::LocalScheduler;
# let mut schedule = LocalScheduler::default();
schedule.register(ScheduledCommand {
    command: "backup:monitor".into(), arguments: vec![],
    expression: "0 3 * * *".into(), timezone: "UTC".into(),
})?;
# assert_eq!(schedule.tasks()[0].expression, "0 3 * * *");
# Ok::<(), Box<dyn std::error::Error>>(())
```

If you want, you can still schedule `backup:run` and `backup:clean` to backup the monitoring application itself.

## Specifying which backups should be monitored

This is the part of the configuration where you can specify which applications should be monitored and when the monitor should consider the backups of a particular application unhealthy.

```rust
# use spatie_backup::{Config, config::MonitoredBackupConfig};
# let mut config = Config::default();
// In this array you can specify which backups should be monitored.
// If a backup does not meet the specified requirements the
// UnhealthyBackupWasFound event will be fired.
config.monitor_backups = vec![
    MonitoredBackupConfig {
        name: std::env::var("APP_NAME").unwrap_or_default(),
        disks: vec!["s3".into()],
        health_checks: std::collections::BTreeMap::from([
            ("MaximumAgeInDays".into(), 1.0),
            ("MaximumStorageInMegabytes".into(), 5000.0),
        ]),
    },
    /*
    MonitoredBackupConfig {
        name: "name of the second app".into(),
        disks: vec!["s3".into()],
        health_checks: std::collections::BTreeMap::from([
            ("MaximumAgeInDays".into(), 1.0),
            ("MaximumStorageInMegabytes".into(), 5000.0),
        ]),
    },
    */
];
# assert_eq!(config.monitor_backups.len(), 1);
# assert_eq!(config.monitor_backups[0].disks, ["s3"]);
```

The `MaximumAgeInDays` check will fail if the latest backup is older than or equal to the specified amount of days. If you don't need this check, just remove it.

The `MaximumStorageInMegabytes` check will fail if the total size of your backups is greater than the specified amount of megabytes. If you don't need this check just remove it.

The `name` of a monitor should match the value you have specified in the `backup.name` key of the config file in the application that is being backed up.

## Get notifications of (un)healthy backups

You can receive notifications when the monitor finds an (un)healthy backup.
Read the section on [notifications](../sending-notifications/overview.md) to learn more.

## Checking all backups

To see the status of all monitored destination filesystems, use this command

```bash
cargo run -- backup:list
```
