---
title: Events
weight: 3
---

These types in `spatie_backup::events` are dispatched through Laravel by the monitor, including when notifications are disabled.

## HealthyBackupWasFound

`HealthyBackupWasFound`

This event is fired when the monitor deems the backups on a destination filesystem to be healthy.

It has two payload properties:

- `disk_name`: a string containing the name of the destination disk.
- `backup_name`: a string containing the name of the backup.

## UnhealthyBackupWasFound

`UnhealthyBackupWasFound`

This event is fired when the monitor deems the backups on a destination filesystem to be unhealthy. It will also be fired if the monitor cannot read from a destination filesystem.

It has three payload properties:

- `disk_name`: a string containing the name of the destination disk.
- `backup_name`: a string containing the name of the backup.
- `failure_messages`: a vector of objects, each containing a `check` (string) and `message` (string) describing what health check failed and why.
