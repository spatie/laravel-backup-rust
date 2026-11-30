---
title: Events
weight: 2
---

Each lifecycle event is a separate type in `spatie_backup::events`. Listen with `with_events` and `laravel::event::Event<spatie_backup::events::BackupWasSuccessful>`, for example. Fields are typed Rust values. The `notifications::Event` envelope is also dispatched for consumers that handle all event kinds. Use mutable `Lifecycle` hooks when you need to change a manifest, archive or database dumper.

## BackupWasSuccessful

`BackupWasSuccessful`

This event is fired when the zip file containing all files that should be backed up has successfully been copied to a destination filesystem.

It has two payload properties:

- `disk_name`: a string containing the name of the destination disk.
- `backup_name`: a string containing the name of the backup.

## BackupHasFailed

`BackupHasFailed`

This event will be fired when something goes wrong while backing up.

It has three payload properties:

- `error`: an error message describing what went wrong.
- `disk_name`: a nullable string containing the name of the destination disk. If this is `null` then something probably went wrong before the backup could be copied to a destination.
- `backup_name`: a nullable string containing the name of the backup.

## BackupManifestWasCreated

`BackupManifestWasCreated`

Internally the package will build up a manifest of files. This manifest contains the dumps of the databases and any files that are selected for backup. All the files in the manifest will be zipped.

It has one payload property `files`, a vector of paths. The `Lifecycle::manifest_was_created` hook receives a mutable `Manifest`.

## BackupZipWasCreated

`BackupZipWasCreated`

This event will be fired right after the zipfile, containing the dumps of the databases and any files that were selected for backup, is created, and before that zip will get copied over to the backup destination(s). You can use this event to do last minute manipulations on the created zip file.

It has one payload property `path` which contains a path to the created zipfile. The `Lifecycle::zip_was_created` hook receives that path.

## DumpingDatabase

`DumpingDatabase`

This event will be fired before dumping the databases. You can use this event to do last minute manipulations on database dumper.

Its payload identifies the connection and database. The `Lifecycle::dumping_database` hook receives a mutable `DbDumper` from the db-dumper crate.
