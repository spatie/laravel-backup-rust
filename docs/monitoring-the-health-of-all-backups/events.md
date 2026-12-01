---
title: Events
weight: 3
---

- Laravel dispatches these types from `spatie_backup::events` during monitoring, including when notifications are disabled.
- Register listeners as shown in the [backup events guide](../taking-backups/events.md).

## HealthyBackupWasFound

- Fired when a destination is reachable and passes all configured checks.
- `disk_name` and `backup_name` identify the destination.
- `backup_summary` summarizes the monitored inventory.

## UnhealthyBackupWasFound

- Fired when a destination cannot be read or fails a configured health check.
- `disk_name` and `backup_name` identify the destination.
- `failure_messages` contains each failing `check` and its `message`. Disk access failures use the check name `IsReachable`.
- `backup_summary` summarizes the monitored inventory.
