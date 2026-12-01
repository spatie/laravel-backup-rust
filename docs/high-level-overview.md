---
title: High level overview
weight: 4
---

## Taking backups

- Select application paths and Laravel database connections to build a ZIP archive.
- Publish the ZIP to configured Laravel storage disks.
- Run `cargo run -- backup:run`, or schedule `backup:run` in the application.
- See [taking backups](taking-backups/overview.md) for source selection, encryption and failure handling.

## Cleaning up old backups

- Run `backup:clean` to remove old archives using consecutive calendar retention windows and an optional storage limit.
- The newest archive is always protected. See [cleanup](cleaning-up-old-backups/overview.md) for retention rules and custom strategies.

## Monitoring the health of all backups

- Run `backup:list` to inspect destination health without notifications.
- Run `backup:monitor` to check reachability, age and storage thresholds and send notifications.
- Configure monitors for this application or other applications that write to accessible disks. See [monitoring](monitoring-the-health-of-all-backups/overview.md).
