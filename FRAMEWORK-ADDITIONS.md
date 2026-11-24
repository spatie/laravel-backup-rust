# Framework additions

`framework/` is a local path dependency based on private `spatie/framework-rust` revision `134cf5b4b69e998a85ec45ef68d184de33ea08eb`. Its original contracts and runtime remain available. Nothing was pushed back to that repository. Replace package-facing traits with a host adapter when the target framework is available; no compatibility with an unavailable framework is claimed.

## Contracts

- `Disk`: added `read`, `write`, `write_with_headers`, `files`, `metadata`, `list_metadata`, and `local_root`, plus `FileMetadata`. Existing byte-based implementations remain valid through compatibility defaults; listing/metadata defaults explicitly fail when unsupported.
- `notifications`: `Notification`, `NotificationLevel`, and synchronous `NotificationChannel`. A message separates subject, channel title, body, ordered fields and webhook data. Routes are JSON supplied by a notifiable.
- `scheduling`: `ScheduledCommand` and `Scheduler` registration, with five-field cron expressions and IANA timezone names. Hosts own supervision and overlap policy.
- `locking`: `AtomicLocks` and an owned `LockGuard`. Hosts can substitute a central lease service without changing backup code.
- Existing `Config`, `Runtime`, `ServiceProvider`, `Container`, `Commands`, `Events`, `Reporter`, and error contracts are reused unchanged.

## Adapters

- `filesystem::LocalDisk`: streamed reads/writes, atomic staging, path/symlink checks, recursive listing and stat metadata. `local_root` allows automatic exclusion of backup output from file selection.
- `cloud::CloudDisk`: S3, Azure Blob and GCS via `object_store` 0.14.2. Writes use 64 KiB copy chunks, an 8 MiB multipart buffer and one concurrent part. Failed multipart uploads abort. Listing uses provider metadata without downloading archive contents. Existing signing/public URL support is retained, though backups do not need public URLs.
- `notifications::MailChannel`: SMTP through a configured `lettre::SmtpTransport`; the standalone host configures STARTTLS. Text bodies include the destination property fields.
- `notifications::WebhookChannel`: Slack attachment payloads, bounded Discord embeds, and generic JSON. Requests have a 30-second timeout, reject redirects, and propagate HTTP errors. Channel customization remains behind `NotificationChannel`.
- `scheduling::LocalScheduler`: validates cron/timezones, runs due registered commands, and deduplicates a minute within the scheduler instance. It is not a durable scheduler or an overlap lock.
- `locking::FileLocks`: OS advisory locks released on guard drop. Contention is recognized using `fs2`'s platform-specific error code; other I/O errors propagate. A common directory is required; unrelated local disks do not coordinate multiple servers.
- `adapters::FileReporter`: append-only JSON-lines command reports. It does not create missing parent directories, rotate logs, redact custom messages or synchronize independent writers.

## Provenance

The filesystem/cloud streaming adapters start from the earlier private media port (`laravel-medialibrary-rust`, revision `8723cfffa576122859dd03509e84bb95f2aa241e`) and add backup inventories, modification timestamps and local-root discovery. The scheduler registration shape follows the earlier private health port (`laravel-health-rust`, revision `ab9d764bcbedf61a1c61b9c97e9ba208ac0a6104`); this copy adds actual due-command execution. No durable queue was needed: backup commands and notification transports are synchronous.

Application files and object listings are represented as vectors and can grow with the number of entries; archive bytes are streamed. The synchronous cloud adapter owns a Tokio runtime and should be called from synchronous host commands, not nested inside an async runtime. Local paths must be trusted against concurrent replacement. Live cloud-provider access and distributed locking have not been exercised here. See [PARITY.md](PARITY.md) for operational and security differences.
