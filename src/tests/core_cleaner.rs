use std::fs;
use std::path::PathBuf;

use crate::core::CleanMode;
use crate::core::cleaner::{CleanResult, secure_delete_file};

fn temp_test_file(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("nullcleaner-{name}-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    fs::write(&path, b"test content").expect("create test file");
    path
}

#[test]
fn dry_run_does_not_delete_file() {
    let path = temp_test_file("dry-run");
    assert!(matches!(
        secure_delete_file(&path, CleanMode::DryRun),
        CleanResult::DryRunFound(12)
    ));
    assert!(path.exists());
    fs::remove_file(path).expect("cleanup test file");
}

#[test]
fn standard_delete_removes_file() {
    let path = temp_test_file("standard-delete");
    assert!(matches!(
        secure_delete_file(&path, CleanMode::Standard),
        CleanResult::Cleaned(12)
    ));
    assert!(!path.exists());
}

#[test]
fn secure_zero_wipes_and_removes_file() {
    let path = temp_test_file("secure-zero");
    assert!(matches!(
        secure_delete_file(&path, CleanMode::SecureZero),
        CleanResult::Cleaned(12)
    ));
    assert!(!path.exists());
}

#[test]
fn secure_zero_cleans_directory_batches_and_reports_bytes() {
    use crate::core::ModuleReport;
    use crate::core::cleaner::{CleanOptions, clean_directory_contents_with_options};

    let root =
        std::env::temp_dir().join(format!("nullcleaner-secure-batch-{}", std::process::id()));
    fs::create_dir_all(&root).expect("create test directory");
    for index in 0..70 {
        fs::write(root.join(format!("{index}.tmp")), b"test content").expect("create file");
    }
    let mut report = ModuleReport::new("secure batch");
    clean_directory_contents_with_options(
        &root,
        true,
        true,
        &|_| true,
        CleanMode::SecureZero,
        &CleanOptions::default(),
        &mut report,
        "test",
    );
    assert_eq!(report.items_cleaned, 70);
    assert_eq!(report.bytes_reclaimed, 840);
    assert_eq!(fs::read_dir(&root).expect("read directory").count(), 0);
    fs::remove_dir(root).expect("cleanup test directory");
}

#[test]
fn clean_options_respect_exclusions_and_min_age_and_serialize_json() {
    use crate::core::cleaner::{CleanOptions, clean_directory_contents_with_options};
    use crate::core::{ModuleReport, SuiteReport};

    let root = std::env::temp_dir().join(format!("open-cleaner-opts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("keep_me")).expect("create excluded dir");
    fs::create_dir_all(root.join("purge_me")).expect("create normal dir");
    let kept = root.join("keep_me/secret.tmp");
    let purged = root.join("purge_me/old.tmp");
    fs::write(&kept, b"keep").expect("write kept");
    fs::write(&purged, b"purge").expect("write purged");

    // 1. min_age_days = 1 must skip newly created files
    let age_opts = CleanOptions {
        min_age_days: Some(1),
        exclusions: Vec::new(),
        schedule_locked_on_reboot: false,
    };
    let mut age_report = ModuleReport::new("age_test");
    clean_directory_contents_with_options(
        &root,
        true,
        true,
        &|_| true,
        CleanMode::Standard,
        &age_opts,
        &mut age_report,
        "TTL test",
    );
    assert_eq!(age_report.items_cleaned, 0);
    assert!(kept.exists() && purged.exists());

    // 2. exclusions must preserve matching directory while cleaning the rest
    let excl_opts = CleanOptions {
        min_age_days: None,
        exclusions: vec!["keep_me".to_string()],
        schedule_locked_on_reboot: false,
    };
    let mut excl_report = ModuleReport::new("excl_test");
    clean_directory_contents_with_options(
        &root,
        true,
        true,
        &|_| true,
        CleanMode::Standard,
        &excl_opts,
        &mut excl_report,
        "Exclusion test",
    );
    assert_eq!(excl_report.items_cleaned, 1);
    assert!(kept.exists());
    assert!(!purged.exists());

    // 3. SuiteReport serializes cleanly to JSON
    let mut suite = SuiteReport::default();
    suite.add_report(excl_report);
    let json = serde_json::to_string(&suite).expect("serialize SuiteReport");
    assert!(json.contains("\"total_cleaned\":1"));

    let _ = fs::remove_dir_all(&root);
}
