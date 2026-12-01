---
title: Events
weight: 2
---

- Laravel dispatches these types from `spatie_backup::events` during cleanup, including when notifications are disabled.
- Register listeners as shown in the [backup events guide](../taking-backups/events.md).

## CleanupWasSuccessful

- Fired after a destination's retention cleanup succeeds, even when no archives need deletion.
- `disk_name` and `backup_name` identify the destination.
- `backup_summary` contains the inventory summary after deletion, or an `error` field if the inventory cannot be read.

## CleanupHasFailed

- Fired when cleanup fails for a destination.
- `disk_name` and `backup_name` are strings identifying the destination, not optional fields.
- `error` describes the cleanup failure.
