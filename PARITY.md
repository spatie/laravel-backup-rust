# PHP differences

This private port follows `spatie/laravel-backup` at `b177b4476871606828095f020b3b2b632cdcddcd`, now integrated with the real `laravel-rust` 0.1.0. It requires Rust 1.99+ and is not published. Database execution belongs to the published `spatie-db-dumper` crate, not a copied dump implementation.

## Retained behavior

- Files and native database dumps in one ZIP; multiple storage destinations and configurable partial failures.
- Includes, exclusions, globs, dotfiles, optional symlink following, empty directories and relative archive paths.
- Store/Deflate/Bzip2/Xz and unencrypted or AES-128/192/256 archives. Passwords protect contents, not entry names.
- Dump compression, filtering, timestamps, filenames, custom dumper and compressor factories.
- Full decrypted-content verification before publication.
- Four console commands, retries, scoped JSON `--config`, cooperative timeout/cancellation, `--isolated` and notification suppression.
- Tiered retention and storage cap with unconditional newest-backup protection; custom cleanup and health checks.
- Backup, cleanup and health events, mutable lifecycle hooks, six mail notifications and 31 message catalogs.

## Framework changes

Configuration, container registration, storage disks, console commands, scheduling, cache locks, events and mail delivery now use Laravel itself. The home-made framework and its interfaces have been deleted. See [FRAMEWORK-ADDITIONS.md](FRAMEWORK-ADDITIONS.md) for the exact integration and limitations.

The framework currently supplies local/S3 disks, not Azure/GCS. Mail uses log/Resend/optional SES, not SMTP. Built-in package notifications send mail; other channels use application Laravel event listeners. Localization remains package content because no framework translation API exists. Dedicated reporters and per-write disk headers are removed. These are breaking changes, not silently emulated APIs.

## API and safety differences

Operations return `Result` and are async. Configuration is typed Rust plus optional JSON, not executable PHP. `backup:list` and command reports print JSON. Dates prefer conventional ZIP filenames and fall back to storage modification metadata. Custom hooks, factories and strategies are Rust values, not class names in configuration.

Unknown configuration keys and invalid paths fail. Archive/destination names reject traversal and require ZIP basenames. Duplicate archive names and dump filenames fail. Each backup owns a unique temporary directory. Full-content verification catches corruption before copying. Local storage uses Laravel's staged writes. Inventories include only immediate ZIP children; custom cleanup cannot remove the newest or foreign files. Sources must be trusted against concurrent replacement.

Retention uses non-overlapping intervals, ISO week-year grouping and clamped calendar-month subtraction. ZIP dates are UTC with two-second precision. Unix permission bits are retained; ownership, ACLs and extended attributes are not. No restore command is added. `--timeout=0` is an immediate deadline. A native process receives the remaining dump timeout but is not killed by a console cancellation flag; synchronous ZIP work can delay console signal callbacks.

Native dump tools do not inherit SQLx session initialization, transactions, sticky routing or reader failover. Dumps use the first configured reader or otherwise the writer. File-backed SQLite resolves against Laravel's base directory; in-memory SQLite is rejected. MongoDB remains available through the external dumper factory, but Laravel itself has no MongoDB connection driver.

## Verification limits

The suite boots real Laravel applications, executes all four commands and the scheduler, creates/query SQLite data through Laravel, dumps with `sqlite3`, reads archives through real local disks and restores SQL into a fresh database. It checks all 20 encryption/compression combinations, gzip/bzip2 dumps, exclusions, corruption, failures, retries, locks, retention, events, log-mail delivery and rendered mail. Native tools are required, and no SQLite restore test is ignored.

Live S3, MySQL, MariaDB, PostgreSQL, Resend and SES delivery are not exercised here. The suite uses no live credentials and sends no external messages. A successful log transport test is not proof of real email delivery. Local validation runs on Linux; the CI matrix also targets macOS and Windows. See [TESTING.md](TESTING.md) for checks and remaining audit findings.
