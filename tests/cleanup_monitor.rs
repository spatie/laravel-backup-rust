//! Retention and health checks against public inventories and Laravel disks.

use chrono::{DateTime, TimeZone, Utc};
use laravel::config::filesystems::LocalDisk;
use spatie_backup::{
    Backup, BackupCollection, BackupDestination, Config, Storage,
    cleanup::{CleanupStrategy, DefaultStrategy, clean},
    config::StrategyConfig,
    monitor::{
        HealthCheck, HealthCheckError, MaximumAgeInDays, MaximumStorageInMegabytes, default_checks,
        statuses,
    },
};
mod common;
use tracing::instrument::WithSubscriber;

fn date(value: &str) -> DateTime<Utc> {
    value.parse().unwrap()
}
fn backups(dates: &[&str]) -> BackupCollection {
    BackupCollection::new(dates.iter().enumerate().map(|(i, d)| Backup {
        path: format!("app/{i}.zip"),
        date: date(d),
        size_in_bytes: 1024 * 1024,
    }))
}

#[test]
fn inventories_keep_newest_first_even_when_constructed_or_deserialized_out_of_order() {
    let entries = vec![
        Backup {
            path: "app/old.zip".into(),
            date: date("2020-01-01T00:00:00Z"),
            size_in_bytes: 3,
        },
        Backup {
            path: "app/a.zip".into(),
            date: date("2026-11-23T11:00:00Z"),
            size_in_bytes: 7,
        },
        Backup {
            path: "app/z.zip".into(),
            date: date("2026-11-23T11:00:00Z"),
            size_in_bytes: 11,
        },
    ];
    let from_json: BackupCollection = serde_json::from_value(serde_json::json!(entries)).unwrap();
    for inventory in [BackupCollection::new(entries), from_json] {
        assert_eq!(
            inventory
                .iter()
                .map(|backup| backup.path.as_str())
                .collect::<Vec<_>>(),
            ["app/z.zip", "app/a.zip", "app/old.zip"]
        );
        assert_eq!(inventory.newest().unwrap().path, "app/z.zip");
        assert_eq!(inventory.oldest().unwrap().path, "app/old.zip");
        assert_eq!(inventory.size(), 21);
        let strategy = DefaultStrategy(StrategyConfig {
            keep_all_backups_for_days: 0,
            keep_daily_backups_for_days: 1,
            keep_weekly_backups_for_weeks: 0,
            keep_monthly_backups_for_months: 0,
            keep_yearly_backups_for_years: 0,
            delete_oldest_backups_when_using_more_megabytes_than: None,
        });
        assert_eq!(
            strategy
                .deletions(&inventory, date("2026-11-23T12:00:00Z"), chrono_tz::UTC)
                .unwrap(),
            ["app/a.zip", "app/old.zip"]
        );
    }
}

#[test]
fn newest_backup_counts_as_the_retained_backup_in_its_calendar_bucket() {
    let inventory = backups(&["2026-11-23T11:00:00Z", "2026-11-23T10:00:00Z"]);
    let strategy = DefaultStrategy(StrategyConfig {
        keep_all_backups_for_days: 0,
        keep_daily_backups_for_days: 3,
        delete_oldest_backups_when_using_more_megabytes_than: None,
        ..Default::default()
    });
    assert_eq!(
        strategy
            .deletions(&inventory, date("2026-11-23T12:00:00Z"), chrono_tz::UTC)
            .unwrap(),
        ["app/1.zip"]
    );
}

#[test]
fn tiered_retention_uses_calendar_days_weeks_months_years_and_preserves_newest() {
    let inventory = backups(&[
        "2026-11-23T11:00:00Z",
        "2026-11-23T10:00:00Z",
        "2026-11-22T10:00:00Z",
        "2026-11-15T12:00:00Z",
        "2026-11-15T10:00:00Z",
        "2026-10-25T12:00:00Z",
        "2026-10-24T10:00:00Z",
        "2026-09-15T12:00:00Z",
        "2026-09-14T10:00:00Z",
        "2026-02-15T12:00:00Z",
        "2026-01-13T10:00:00Z",
        "2025-02-15T12:00:00Z",
        "2025-01-13T10:00:00Z",
        "2020-01-13T10:00:00Z",
    ]);
    let strategy = DefaultStrategy(StrategyConfig {
        delete_oldest_backups_when_using_more_megabytes_than: None,
        ..Default::default()
    });
    let deleted = strategy
        .deletions(&inventory, date("2026-11-23T12:00:00Z"), chrono_tz::UTC)
        .unwrap();
    assert_eq!(
        deleted,
        [
            "app/4.zip",
            "app/6.zip",
            "app/8.zip",
            "app/10.zip",
            "app/12.zip",
            "app/13.zip"
        ]
    );
    let strategy = DefaultStrategy(StrategyConfig {
        delete_oldest_backups_when_using_more_megabytes_than: Some(0),
        ..Default::default()
    });
    let deleted = strategy
        .deletions(&inventory, date("2026-11-23T12:00:00Z"), chrono_tz::UTC)
        .unwrap();
    assert_eq!(deleted.len(), inventory.count() - 1);
    assert!(!deleted.contains(&"app/0.zip".into()));

    let strategy = DefaultStrategy(StrategyConfig {
        keep_all_backups_for_days: 0,
        keep_daily_backups_for_days: 0,
        keep_weekly_backups_for_weeks: 2,
        keep_monthly_backups_for_months: 0,
        keep_yearly_backups_for_years: 0,
        delete_oldest_backups_when_using_more_megabytes_than: None,
    });
    let inventory = backups(&[
        "2021-01-08T12:00:00Z",
        "2021-01-01T12:00:00Z",
        "2020-12-31T12:00:00Z",
        "2020-12-27T12:00:00Z",
    ]);
    assert_eq!(
        strategy
            .deletions(&inventory, date("2021-01-08T12:00:00Z"), chrono_tz::UTC)
            .unwrap(),
        ["app/2.zip"]
    );

    let strategy = DefaultStrategy(StrategyConfig {
        keep_weekly_backups_for_weeks: 0,
        keep_monthly_backups_for_months: 1,
        ..strategy.0
    });
    let inventory = backups(&[
        "2025-03-31T12:00:00Z",
        "2025-03-01T12:00:00Z",
        "2025-02-28T12:00:00Z",
        "2025-02-28T11:59:59Z",
    ]);
    assert_eq!(
        strategy
            .deletions(&inventory, date("2025-03-31T12:00:00Z"), chrono_tz::UTC)
            .unwrap(),
        ["app/3.zip"]
    );
}
#[test]
fn age_and_size_checks_disagree_at_their_exact_boundaries() {
    let inventory = backups(&["2026-11-22T12:00:00Z", "2026-11-21T12:00:00Z"]);
    let now = date("2026-11-23T12:00:00Z");
    assert_eq!(
        MaximumAgeInDays.check_health(&inventory, now, 1.0),
        Err(HealthCheckError::TooOld(date("2026-11-22T12:00:00Z")))
    );
    assert!(
        MaximumAgeInDays
            .check_health(&inventory, now - chrono::Duration::milliseconds(1), 1.0)
            .is_ok()
    );
    assert_eq!(
        MaximumAgeInDays.check_health(&BackupCollection::default(), now, 1.0),
        Err(HealthCheckError::NoBackups)
    );
    assert!(
        MaximumStorageInMegabytes
            .check_health(&inventory, now, 2.0)
            .is_ok()
    );
    assert_eq!(
        MaximumStorageInMegabytes.check_health(&inventory, now, 1.999),
        Err(HealthCheckError::StorageExceeded {
            bytes: 2 * 1024 * 1024,
            maximum_megabytes: 1.999,
        })
    );
    // PHP MaximumAgeInDaysTest: fractional days must not be truncated to whole days.
    for (days, seconds) in [(1.0 / 24.0, 3600), (1.5, 129600)] {
        let latest = backups(&["2026-11-23T12:00:00Z"]);
        assert!(
            MaximumAgeInDays
                .check_health(&latest, now + chrono::Duration::seconds(seconds - 1), days)
                .is_ok()
        );
        assert!(
            MaximumAgeInDays
                .check_health(&latest, now + chrono::Duration::seconds(seconds), days)
                .is_err()
        );
        assert!(
            MaximumAgeInDays
                .check_health(&latest, now + chrono::Duration::seconds(seconds + 1), days)
                .is_err()
        );
    }
}

#[test]
fn expired_storage_does_not_count_against_retained_backups() {
    // PHP CleanupCommandTest: expired files are already removed before enforcing the storage cap.
    let inventory = backups(&[
        "2026-11-22T12:00:00Z",
        "2026-11-21T12:00:00Z",
        "2016-11-23T12:00:00Z",
    ]);
    let strategy = DefaultStrategy(StrategyConfig {
        delete_oldest_backups_when_using_more_megabytes_than: Some(2),
        ..Default::default()
    });
    assert_eq!(
        strategy
            .deletions(&inventory, date("2026-11-23T12:00:00Z"), chrono_tz::UTC)
            .unwrap(),
        ["app/2.zip"]
    );
}
#[laravel::test(app = common::app)]
async fn storage_limit_warnings_count_only_extra_deletions_per_destination() {
    for (limit, logging, extra, warnings) in [
        (Some(1), true, 2, 2),
        (Some(2), true, 1, 2),
        (Some(3), true, 0, 0),
        (Some(0), true, 2, 2),
        (None, true, 0, 0),
        (Some(1), false, 2, 0),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut storage = Storage::default();
        let mut config = Config::default();
        config.backup.name = "app".into();
        config.backup.destination.disks = vec!["first".into(), "second".into()];
        config.log_enabled = logging;
        config
            .cleanup
            .default_strategy
            .delete_oldest_backups_when_using_more_megabytes_than = limit;
        let content = vec![0; 1024 * 1024];
        for disk in &config.backup.destination.disks {
            storage
                .add(disk, LocalDisk::new(root.path().join(disk)))
                .unwrap();
            for timestamp in [
                "2020-01-01-00-00-00",
                "2026-11-21-10-00-00",
                "2026-11-22-10-00-00",
                "2026-11-23-10-00-00",
            ] {
                storage
                    .disk(disk)
                    .unwrap()
                    .put(&format!("app/{timestamp}.zip"), content.clone())
                    .await
                    .unwrap();
            }
        }
        let log_path = root.path().join("warnings.log");
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_max_level(tracing::Level::WARN)
            .with_writer(std::sync::Mutex::new(
                std::fs::File::create(&log_path).unwrap(),
            ))
            .finish();
        let subscriber = tracing::Dispatch::new(subscriber);
        let removed = clean(
            &config,
            &storage,
            &DefaultStrategy(config.cleanup.default_strategy.clone()),
            &(),
            date("2026-11-23T12:00:00Z"),
        )
        .with_subscriber(subscriber.clone())
        .await
        .unwrap();
        assert_eq!(removed.len(), 2 * (1 + extra));
        let output = std::fs::read_to_string(&log_path).unwrap();
        assert_eq!(output.lines().count(), warnings, "{output}");
        if warnings > 0 {
            let noun = if extra == 1 { "backup" } else { "backups" };
            for disk in &config.backup.destination.disks {
                let line = output
                    .lines()
                    .find(|line| line.contains(&format!("disk_name=\"{disk}\"")))
                    .unwrap();
                assert!(
                    line.contains(&format!(
                        "Deleted {extra} {noun} because the storage limit of {} MB was exceeded.",
                        limit.unwrap()
                    )),
                    "{line}"
                );
                assert!(line.contains(
                    "Consider increasing delete_oldest_backups_when_using_more_megabytes_than."
                ));
            }
        }
        for disk in &config.backup.destination.disks {
            let inventory = BackupDestination::create(disk, "app")
                .unwrap()
                .backups(&storage, chrono_tz::UTC)
                .await
                .unwrap();
            assert_eq!(inventory.count(), 3 - extra);
            assert_eq!(
                inventory.newest().unwrap().path,
                "app/2026-11-23-10-00-00.zip"
            );
        }
        let removed = clean(
            &config,
            &storage,
            &DefaultStrategy(config.cleanup.default_strategy.clone()),
            &(),
            date("2026-11-23T12:00:00Z"),
        )
        .with_subscriber(subscriber)
        .await
        .unwrap();
        assert!(removed.is_empty());
        assert_eq!(std::fs::read_to_string(log_path).unwrap(), output);
    }
}

#[laravel::test(app = common::app)]
async fn inventory_cleanup_and_reachability_are_observable_through_real_disks() {
    let root = tempfile::tempdir().unwrap();
    let mut storage = Storage::default();
    storage.add("local", LocalDisk::new(root.path())).unwrap();
    for key in [
        "app/2020-01-01-00-00-00.zip",
        "app/2026-11-23-10-00-00.zip",
        "app/nested/2020-01-01-00-00-00.zip",
        "application/2020-01-01-00-00-00.zip",
        "app/not-a-backup.txt",
    ] {
        storage
            .disk("local")
            .unwrap()
            .put(key, "zip")
            .await
            .unwrap();
    }
    let mut config = Config::default();
    config.backup.name = "app".into();
    config.backup.destination.disks = vec!["local".into()];
    config.monitor_backups[0].name = "app".into();
    let destination = BackupDestination::create("local", "app").unwrap();
    let inventory = destination.backups(&storage, chrono_tz::UTC).await.unwrap();
    assert_eq!(inventory.count(), 2);
    assert_eq!(
        inventory.newest().unwrap().date,
        Utc.with_ymd_and_hms(2026, 11, 23, 10, 0, 0).unwrap()
    );
    let removed = clean(
        &config,
        &storage,
        &DefaultStrategy::default(),
        &(),
        date("2026-11-23T12:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(removed, ["app/2020-01-01-00-00-00.zip"]);
    assert!(
        storage
            .disk("local")
            .unwrap()
            .get("app/nested/2020-01-01-00-00-00.zip")
            .await
            .is_ok()
    );
    assert!(
        storage
            .disk("local")
            .unwrap()
            .get("application/2020-01-01-00-00-00.zip")
            .await
            .is_ok()
    );
    assert!(
        storage
            .disk("local")
            .unwrap()
            .get("app/not-a-backup.txt")
            .await
            .is_ok()
    );
    let status = statuses(
        &config,
        &storage,
        &default_checks(),
        date("2026-11-23T12:00:00Z"),
    )
    .await
    .unwrap();
    assert!(status[0].is_healthy());
    config.monitor_backups[0].disks = vec!["unreachable".into()];
    let status = statuses(
        &config,
        &storage,
        &default_checks(),
        date("2026-11-23T12:00:00Z"),
    )
    .await
    .unwrap();
    assert!(!status[0].reachable);
    assert!(!status[0].is_healthy());
    assert_eq!(status[0].failure_messages.len(), 1);
    assert_eq!(status[0].failure_messages[0].check, "IsReachable");
    config.monitor_backups.clear();
    assert!(
        statuses(
            &config,
            &storage,
            &default_checks(),
            date("2026-11-23T12:00:00Z")
        )
        .await
        .unwrap()
        .is_empty()
    );
}
