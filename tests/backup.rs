//! Archive creation, source selection and publication through Laravel storage.

use chrono::{TimeZone, Utc};
use futures_util::TryStreamExt;
use laravel::config::filesystems::LocalDisk;
use spatie_backup::{
    BackupJob, Config, Lifecycle, Manifest, Result, RunOptions, Storage,
    config::{Compression, Encryption},
    database::DbDumperFactory,
};
use std::{fs, io::Read, path::Path, sync::Arc};
mod common;

fn fixture() -> (tempfile::TempDir, Config, Storage) {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir_all(source.join("empty")).unwrap();
    fs::create_dir_all(source.join("excluded")).unwrap();
    fs::write(source.join("hello.txt"), "original contents").unwrap();
    let modified: std::time::SystemTime =
        Utc.with_ymd_and_hms(2024, 3, 7, 12, 34, 56).unwrap().into();
    fs::OpenOptions::new()
        .write(true)
        .open(source.join("hello.txt"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(modified))
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(source.join("hello.txt"), fs::Permissions::from_mode(0o751)).unwrap();
    }
    fs::write(source.join(".env"), "APP_NAME=example").unwrap();
    fs::write(source.join("excluded/secret"), "do not copy").unwrap();
    let mut config = Config::default();
    config.backup.source.files.include = vec![source.clone()];
    config.backup.source.files.relative_path = Some(source.clone());
    config.backup.source.databases = Some(vec![]);
    config.backup.source.files.exclude = vec![source.join("excluded").to_str().unwrap().into()];
    config.backup.temporary_directory = source.join("temp");
    config.backup.verify_backup = true;
    let mut storage = Storage::default();
    storage
        .add("local", LocalDisk::new(source.join("backups")))
        .unwrap();
    storage
        .add("secondary", LocalDisk::new(root.path().join("secondary")))
        .unwrap();
    (root, config, storage)
}
async fn run(
    config: &Config,
    storage: &Storage,
    options: RunOptions,
    hooks: &dyn Lifecycle,
) -> Result<spatie_backup::BackupReport> {
    BackupJob {
        config,
        storage,
        options,
        lifecycle: hooks,
        dumpers: &DbDumperFactory::default(),
    }
    .run(Utc.with_ymd_and_hms(2026, 11, 23, 14, 5, 6).unwrap())
    .await
}
#[laravel::test(app = common::app)]
async fn encrypted_archives_round_trip_on_two_real_disks_and_exclude_their_own_output() {
    for encryption in [
        Encryption::None,
        Encryption::Aes128,
        Encryption::Aes192,
        Encryption::Aes256,
        Encryption::Default,
    ] {
        for compression in [
            Compression::Store,
            Compression::Deflate,
            Compression::Bzip2,
            Compression::Xz,
        ] {
            let (_root, mut config, storage) = fixture();
            config.backup.password = Some("correct horse battery staple".into());
            config.backup.encryption = encryption;
            config.backup.destination.compression_method = compression;
            config.backup.destination.disks.push("secondary".into());
            let report = run(&config, &storage, RunOptions::default(), &())
                .await
                .unwrap();
            assert_eq!(report.successful_disks, ["local", "secondary"]);
            let key = format!("laravel-backup/{}", report.filename);
            let bytes = storage.disk("local").unwrap().get(&key).await.unwrap();
            assert_eq!(
                bytes,
                storage.disk("secondary").unwrap().get(&key).await.unwrap()
            );
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
            assert_eq!(zip.len(), 3);
            let entry = zip
                .by_name_decrypt("hello.txt", b"correct horse battery staple")
                .unwrap();
            assert_eq!(
                entry.last_modified().unwrap(),
                zip::DateTime::from_date_and_time(2024, 3, 7, 12, 34, 56).unwrap()
            );
            #[cfg(unix)]
            assert_eq!(entry.unix_mode().unwrap() & 0o777, 0o751);
            drop(entry);
            let mut restored = String::new();
            zip.by_name_decrypt("hello.txt", b"correct horse battery staple")
                .unwrap()
                .read_to_string(&mut restored)
                .unwrap();
            assert_eq!(restored, "original contents");
            assert!(
                zip.by_name_decrypt(".env", b"correct horse battery staple")
                    .is_ok()
            );
            assert!(zip.by_name("empty/").is_ok());
            assert!(zip.file_names().map(|name| name.unwrap()).all(
                |name| !name.contains("excluded")
                    && !name.contains("temp")
                    && !name.contains("laravel-backup")
            ));
            if !matches!(encryption, Encryption::None) {
                assert!(zip.by_name_decrypt("hello.txt", b"wrong password").is_err());
            }
            assert_eq!(
                fs::read_dir(&config.backup.temporary_directory)
                    .unwrap()
                    .count(),
                0
            );
        }
    }
}
#[cfg(unix)]
#[laravel::test(app = common::app)]
async fn archive_entries_preserve_filename_spaces_and_reject_control_characters() {
    let (_root, config, storage) = fixture();
    let files = [
        (" leading.txt", "leading space"),
        ("trailing.txt ", "trailing space"),
    ];
    for (name, contents) in files {
        fs::write(config.backup.source.files.include[0].join(name), contents).unwrap();
    }
    let report = run(&config, &storage, RunOptions::default(), &())
        .await
        .unwrap();
    let bytes = storage
        .disk("local")
        .unwrap()
        .get(&format!("laravel-backup/{}", report.filename))
        .await
        .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for (name, contents) in files {
        let mut restored = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut restored)
            .unwrap();
        assert_eq!(restored, contents);
    }
    fs::write(
        config.backup.source.files.include[0].join("tabbed.txt\t"),
        "tabbed name",
    )
    .unwrap();
    assert!(matches!(
        run(&config, &storage, RunOptions::default(), &()).await,
        Err(spatie_backup::Error::Invalid(_))
    ));
}

#[laravel::test(app = common::app)]
async fn bracketed_destinations_are_excluded_from_repeated_backups() {
    let (_root, mut config, storage) = fixture();
    config.backup.name = "Shop [staging]".into();
    let source = &config.backup.source.files.include[0];
    fs::create_dir_all(source.join("Shop [staging]")).unwrap();
    fs::create_dir_all(source.join("Shop s")).unwrap();
    fs::write(source.join("Shop [staging]/old.zip"), "previous backup").unwrap();
    fs::write(source.join("Shop s/keep.txt"), "keep this file").unwrap();
    config.backup.source.files.exclude = vec![source.join("Shop [staging]").display().to_string()];
    for filename in ["first.zip", "second.zip"] {
        run(
            &config,
            &storage,
            RunOptions {
                filename: Some(filename.into()),
                ..Default::default()
            },
            &(),
        )
        .await
        .unwrap();
        let bytes = storage
            .disk("local")
            .unwrap()
            .get(&format!("Shop [staging]/{filename}"))
            .await
            .unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut restored = String::new();
        zip.by_name("Shop s/keep.txt")
            .unwrap()
            .read_to_string(&mut restored)
            .unwrap();
        assert_eq!(restored, "keep this file");
        assert!(
            zip.file_names()
                .map(|name| name.unwrap())
                .all(|name| { !name.contains("Shop [staging]") && !name.ends_with(".zip") })
        );
    }
}

#[test]
fn literal_bracketed_includes_and_glob_exclusions_remain_distinct() {
    use spatie_backup::FileSelection;
    let root = tempfile::tempdir().unwrap();
    let base = root.path().canonicalize().unwrap();
    for directory in ["Shop [staging]", "Shop s", "Shop ["] {
        fs::create_dir(base.join(directory)).unwrap();
        fs::write(base.join(directory).join("keep.txt"), "keep").unwrap();
        fs::write(base.join(directory).join("debug.log"), "log").unwrap();
    }
    for directory in ["Shop [staging]", "Shop ["] {
        let selection = FileSelection::create([base.join(directory)]);
        let mut selected = selection.selected_files(&[]).unwrap();
        selected.sort();
        assert_eq!(
            selected,
            [
                base.join(directory).join("debug.log"),
                base.join(directory).join("keep.txt")
            ]
        );
    }
    let mut selection = FileSelection::create([base.clone()]);
    selection.exclude_files_from([base.join("Shop [staging]/*.log").display().to_string()]);
    let selected = selection.selected_files(&[]).unwrap();
    assert!(!selected.contains(&base.join("Shop s/debug.log")));
    assert!(selected.contains(&base.join("Shop [staging]/debug.log")));
    assert!(selected.contains(&base.join("Shop s/keep.txt")));
}

struct AddFile(std::path::PathBuf);
#[async_trait::async_trait]
impl Lifecycle for AddFile {
    fn manifest_was_created(&self, manifest: &mut Manifest) -> Result<()> {
        manifest.add_files([self.0.clone()]);
        Ok(())
    }
}
#[laravel::test(app = common::app)]
async fn manifest_hook_and_runtime_filters_change_archive_contents() {
    let (root, mut config, storage) = fixture();
    let extra = root.path().join("extra.txt");
    fs::write(&extra, "extra").unwrap();
    config.backup.destination.filename_prefix = "prefix-".into();
    let options = RunOptions {
        only_files: true,
        filename: Some("my-backup.zip".into()),
        filename_suffix: Some("extra".into()),
        only_to_disk: Some("secondary".into()),
        destination_path: Some("custom/path".into()),
        exclude: vec![
            config.backup.source.files.include[0]
                .join(".env")
                .to_str()
                .unwrap()
                .into(),
        ],
        ..Default::default()
    };
    config.backup.destination.disks.push("secondary".into());
    let report = run(&config, &storage, options, &AddFile(extra))
        .await
        .unwrap();
    assert_eq!(report.filename, "prefix-my-backup-extra.zip");
    assert_eq!(report.successful_disks, ["secondary"]);
    let bytes = storage
        .disk("secondary")
        .unwrap()
        .get("custom/path/prefix-my-backup-extra.zip")
        .await
        .unwrap();
    let zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    assert!(
        zip.file_names()
            .map(|name| name.unwrap())
            .any(|name| name.ends_with("extra.txt"))
    );
    assert!(
        !zip.file_names()
            .map(|name| name.unwrap())
            .any(|name| name == ".env")
    );
}
#[laravel::test(app = common::app)]
async fn destination_failures_are_reported_and_cannot_succeed_if_every_disk_fails() {
    let (_root, mut config, storage) = fixture();
    config.backup.destination.disks = vec!["missing".into(), "secondary".into()];
    assert!(
        run(&config, &storage, RunOptions::default(), &())
            .await
            .is_err()
    );
    config.backup.destination.continue_on_failure = true;
    let report = run(&config, &storage, RunOptions::default(), &())
        .await
        .unwrap();
    assert_eq!(report.successful_disks, ["secondary"]);
    assert_eq!(report.failures[0].0, "missing");
    config.backup.destination.disks = vec!["missing".into()];
    assert!(matches!(
        run(&config, &storage, RunOptions::default(), &())
            .await
            .unwrap_err(),
        spatie_backup::Error::NoSuccessfulDestination
    ));
    assert_eq!(
        fs::read_dir(&config.backup.temporary_directory)
            .unwrap()
            .count(),
        0
    );
}
#[laravel::test(app = common::app)]
async fn unsafe_options_empty_sources_missing_sources_and_timeouts_fail_without_publishing() {
    let (_root, mut config, storage) = fixture();
    for options in [
        RunOptions {
            filename: Some("../escape.zip".into()),
            ..Default::default()
        },
        RunOptions {
            only_files: true,
            only_db: true,
            ..Default::default()
        },
        RunOptions {
            only_to_disk: Some("missing".into()),
            ..Default::default()
        },
    ] {
        assert!(run(&config, &storage, options, &()).await.is_err());
    }
    assert!(matches!(
        run(
            &config,
            &storage,
            RunOptions {
                timeout: Some(0),
                ..Default::default()
            },
            &(),
        )
        .await,
        Err(spatie_backup::Error::Timeout)
    ));
    config.backup.source.files.include.clear();
    assert!(
        run(&config, &storage, RunOptions::default(), &())
            .await
            .is_err()
    );
    config
        .backup
        .source
        .files
        .include
        .push("missing-source".into());
    assert!(
        run(&config, &storage, RunOptions::default(), &())
            .await
            .is_err()
    );
    assert!(
        storage
            .disk("local")
            .unwrap()
            .files("laravel-backup")
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .is_empty()
    );
}
#[laravel::test(app = common::app)]
async fn verification_reads_contents_not_just_the_central_directory() {
    struct Corrupt;
    #[async_trait::async_trait]
    impl Lifecycle for Corrupt {
        fn zip_was_created(&self, path: &Path) -> Result<()> {
            spatie_backup::backup::verify_archive(path, 3, None)?;
            assert!(matches!(
                spatie_backup::backup::verify_archive(path, 4, None),
                Err(spatie_backup::Error::Verification {
                    expected: 4,
                    actual: 3,
                })
            ));
            let mut bytes = fs::read(path)?;
            let start = bytes
                .windows(b"original contents".len())
                .position(|s| s == b"original contents")
                .unwrap();
            bytes[start] ^= 1;
            assert_eq!(
                zip::ZipArchive::new(std::io::Cursor::new(&bytes))
                    .unwrap()
                    .len(),
                3
            );
            fs::write(path, bytes)?;
            Ok(())
        }
    }
    let (_root, mut config, storage) = fixture();
    config.backup.destination.compression_method = Compression::Store;
    assert!(
        run(&config, &storage, RunOptions::default(), &Corrupt)
            .await
            .is_err()
    );
    assert!(
        storage
            .disk("local")
            .unwrap()
            .files("laravel-backup")
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .is_empty()
    );
}
#[laravel::test(app = common::app)]
async fn cancellation_before_publication_cleans_temporary_archives() {
    let (_root, config, storage) = fixture();
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    struct Cancel(Arc<std::sync::atomic::AtomicBool>);
    #[async_trait::async_trait]
    impl Lifecycle for Cancel {
        fn zip_was_created(&self, _path: &Path) -> Result<()> {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }
    }
    let error = run(
        &config,
        &storage,
        RunOptions {
            cancelled: Some(flag.clone()),
            ..Default::default()
        },
        &Cancel(flag),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, spatie_backup::Error::Cancelled));
    assert!(
        storage
            .disk("local")
            .unwrap()
            .files("laravel-backup")
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fs::read_dir(&config.backup.temporary_directory)
            .unwrap()
            .count(),
        0
    );
}
#[cfg(unix)]
#[test]
fn symlink_following_exclusions_dot_globs_and_cycles() {
    use spatie_backup::FileSelection;

    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap();
    let source = path.join("source");
    fs::create_dir_all(source.join(".hidden")).unwrap();
    fs::write(source.join(".hidden/data"), "hidden").unwrap();
    fs::write(source.join("keep"), "keep").unwrap();
    let external = path.join("outside");
    fs::write(&external, "outside").unwrap();
    std::os::unix::fs::symlink(&external, source.join("linked")).unwrap();
    let mut selection = FileSelection::create([source.clone()]);
    selection.exclude_files_from([source.join(".*").to_str().unwrap().into()]);
    let files = selection.selected_files(&[]).unwrap();
    assert!(files.contains(&source.join("keep")));
    assert!(!files.iter().any(|p| p == &external || p.ends_with("data")));
    selection.should_follow_links(true);
    assert!(selection.selected_files(&[]).unwrap().contains(&external));
    std::os::unix::fs::symlink(&source, source.join("cycle")).unwrap();
    assert!(matches!(
        selection.selected_files(&[]),
        Err(spatie_backup::Error::Walk(_))
    ));
}

#[cfg(unix)]
#[test]
fn deep_file_selection_respects_descriptor_limit() {
    use spatie_backup::FileSelection;

    if std::env::var_os("BACKUP_DESCRIPTOR_LIMIT_TEST").is_none() {
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg("ulimit -n 64 && exec \"$1\" --exact deep_file_selection_respects_descriptor_limit --nocapture")
            .arg("sh")
            .arg(std::env::current_exe().unwrap())
            .env("BACKUP_DESCRIPTOR_LIMIT_TEST", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        return;
    }

    let root = tempfile::tempdir().unwrap();
    let source = root.path().canonicalize().unwrap();
    let mut deepest = source.clone();
    for _ in 0..96 {
        deepest.push("d");
    }
    fs::create_dir_all(&deepest).unwrap();
    let file = deepest.join("data.txt");
    fs::write(&file, "deep backup contents").unwrap();

    for follow_links in [false, true] {
        let mut selection = FileSelection::create([source.clone()]);
        selection.should_follow_links(follow_links);
        let files = selection.selected_files(&[]).unwrap();
        assert_eq!(files.len(), 97);
        assert!(files.contains(&file));
    }
}
