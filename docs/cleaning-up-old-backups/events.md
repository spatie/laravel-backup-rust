---
title: Events
weight: 2
---

These types in `spatie_backup::events` are dispatched through Laravel during cleanup, including when notifications are disabled.

## CleanupWasSuccessful

`CleanupWasSuccessful`

This event is fired when old backups are successfully removed from a destination filesystem.

It has two payload properties:

- `disk_name`: a string containing the name of the destination disk.
- `backup_name`: a string containing the name of the backup.

## CleanupHasFailed

`CleanupHasFailed`

This event is fired when something goes wrong while cleaning up.

It has three payload properties:

- `error`: an error message describing what went wrong.
- `disk_name`: a nullable string containing the name of the destination disk. If this is `null` then something probably went wrong before even connecting to one of the backup destinations.
- `backup_name`: a nullable string containing the name of the backup.
