use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::core::{CleanMode, ModuleReport};
use crate::modules::registry::RegistryAnalyzer;

struct RegistrySandboxGuard {
    prefix: String,
}

impl Drop for RegistrySandboxGuard {
    fn drop(&mut self) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(&self.prefix);
    }
}

#[test]
fn context_menu_removes_only_missing_commands_and_handlers() {
    let prefix = format!(r"Software\nullcleaner_context_test_{}", std::process::id());
    let _guard = RegistrySandboxGuard {
        prefix: prefix.clone(),
    };
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let base = format!(r"{prefix}\Software\Classes\*\shell");
    for (name, command) in [
        ("broken", r"C:\__nullcleaner_missing__\app.exe"),
        ("valid", r"C:\Windows\System32\cmd.exe"),
    ] {
        let (key, _) = root
            .create_subkey(format!(r"{base}\{name}\command"))
            .unwrap();
        key.set_value("", &command).unwrap();
    }
    let handlers = format!(r"{prefix}\Software\Classes\*\shellex\ContextMenuHandlers");
    let (missing, _) = root.create_subkey(format!(r"{handlers}\missing")).unwrap();
    missing
        .set_value("", &"{11111111-1111-1111-1111-111111111111}")
        .unwrap();
    let (valid, _) = root.create_subkey(format!(r"{handlers}\valid")).unwrap();
    valid
        .set_value("", &"{22222222-2222-2222-2222-222222222222}")
        .unwrap();
    root.create_subkey(format!(
        r"{prefix}\Software\Classes\CLSID\{{22222222-2222-2222-2222-222222222222}}"
    ))
    .unwrap();
    let analyzer = RegistryAnalyzer::with_prefix(&prefix);
    let mut scan = ModuleReport::new("context");
    analyzer.audit_context_menu(CleanMode::DryRun, &mut scan);
    assert_eq!(scan.items_scanned, 2);
    let mut report = ModuleReport::new("context");
    analyzer.audit_context_menu(CleanMode::Standard, &mut report);
    assert_eq!(report.items_cleaned, 2);
    assert!(root.open_subkey(format!(r"{base}\valid")).is_ok());
    assert!(root.open_subkey(format!(r"{handlers}\valid")).is_ok());
}

#[test]
fn registry_targets_scan_and_purge_broken_keys_while_preserving_valid_keys() {
    let prefix = format!(r"Software\nullcleaner_test_{}", std::process::id());
    let _guard = RegistrySandboxGuard {
        prefix: prefix.clone(),
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(&prefix);

    let valid_exe = r"C:\Windows\System32\cmd.exe";
    let missing_exe = r"C:\__nullcleaner_nonexistent_dir_999__\missing_app.exe";

    // 1. reg_app_paths: 1 broken subkey, 1 valid subkey
    let (broken_app, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\App Paths\broken.exe"
        ))
        .expect("create broken App Path");
    broken_app
        .set_value("", &missing_exe)
        .expect("set broken App Path value");
    drop(broken_app);

    let (valid_app, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\App Paths\valid.exe"
        ))
        .expect("create valid App Path");
    valid_app
        .set_value("", &valid_exe)
        .expect("set valid App Path value");
    drop(valid_app);

    // 2. reg_mui_cache: 1 broken entry, 1 valid entry
    let (mui_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache"
        ))
        .expect("create MuiCache key");
    mui_key
        .set_value(
            format!("{missing_exe}.FriendlyAppName"),
            &"Missing Application",
        )
        .expect("set broken MuiCache");
    mui_key
        .set_value(format!("{valid_exe}.FriendlyAppName"), &"Command Prompt")
        .expect("set valid MuiCache");
    drop(mui_key);

    // 3. reg_startup: 1 broken startup value, 1 valid startup value
    let (run_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Run"
        ))
        .expect("create Run key");
    run_key
        .set_value("BrokenLauncher", &format!("\"{missing_exe}\" --minimized"))
        .expect("set broken Run");
    run_key
        .set_value("ValidLauncher", &format!("\"{valid_exe}\" /c echo ok"))
        .expect("set valid Run");
    drop(run_key);

    // 4. reg_appcompat_store: 1 broken value, 1 valid value
    let (compat_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers"
        ))
        .expect("create Layers key");
    compat_key
        .set_value(missing_exe, &"~ RUNASADMIN")
        .expect("set broken AppCompat");
    compat_key
        .set_value(valid_exe, &"~ RUNASADMIN")
        .expect("set valid AppCompat");
    drop(compat_key);

    // 5. reg_run_mru: 2 MRU entries
    let (run_mru, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU"
        ))
        .expect("create RunMRU key");
    run_mru.set_value("a", &"dxdiag\\1").expect("set RunMRU a");
    run_mru.set_value("MRUList", &"a").expect("set RunMRU list");
    drop(run_mru);

    // 6. reg_opensave_mru: 1 LastVisited value + 1 OpenSavePidlMRU subkey value
    let (lv_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\LastVisitedPidlMRU"
        ))
        .expect("create LastVisitedPidlMRU");
    lv_key
        .set_value("MRUListEx", &0u32)
        .expect("set LastVisitedPidlMRU value");
    drop(lv_key);

    let (os_pdf_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\OpenSavePidlMRU\pdf"
        ))
        .expect("create OpenSavePidlMRU\\pdf");
    os_pdf_key
        .set_value("0", &1u32)
        .expect("set OpenSavePidlMRU\\pdf value");
    drop(os_pdf_key);

    let analyzer = RegistryAnalyzer::with_prefix(&prefix);
    let targets = [
        ("reg_app_paths", 1usize),
        ("reg_mui_cache", 1usize),
        ("reg_startup", 1usize),
        ("reg_appcompat_store", 1usize),
        ("reg_run_mru", 2usize),
        ("reg_opensave_mru", 2usize),
    ];

    for (tid, expected_count) in targets {
        // Step 1: DryRun Pre-Scan
        let mut dry_report = ModuleReport::new(tid);
        assert!(analyzer.clean_target(tid, CleanMode::DryRun, &mut dry_report));
        assert_eq!(
            dry_report.items_scanned, expected_count,
            "DryRun scan count mismatch for {tid}"
        );
        assert_eq!(dry_report.items_cleaned, 0);

        // Step 2: Standard Purge
        let mut clean_report = ModuleReport::new(tid);
        assert!(analyzer.clean_target(tid, CleanMode::Standard, &mut clean_report));
        assert_eq!(
            clean_report.items_cleaned, expected_count,
            "Standard purge count mismatch for {tid}"
        );
        assert_eq!(clean_report.items_failed, 0, "Purge had failures for {tid}");

        // Step 3: Post-Purge DryRun Verification (must be 0 remaining)
        let mut post_report = ModuleReport::new(tid);
        assert!(analyzer.clean_target(tid, CleanMode::DryRun, &mut post_report));
        assert_eq!(
            post_report.items_scanned, 0,
            "Post-purge scan should find 0 remaining broken entries for {tid}"
        );
    }

    // Step 4: Verify valid executables were preserved untouched
    assert!(
        hkcu.open_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\App Paths\valid.exe"
        ))
        .is_ok(),
        "Valid App Path key should be preserved"
    );
    let run_check = hkcu
        .open_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Run"
        ))
        .expect("open Run key");
    assert!(
        run_check.get_value::<String, _>("ValidLauncher").is_ok(),
        "Valid Startup Run entry should be preserved"
    );
}

#[test]
fn registry_parallel_batch_and_mui_dedup_work_accurately() {
    use crate::modules::CleanerModule;

    let prefix = format!(r"Software\OpenCleanerTestBatch_{}", std::process::id());
    let _guard = RegistrySandboxGuard {
        prefix: prefix.clone(),
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(&prefix);

    let valid_exe = r"C:\Windows\System32\cmd.exe";

    // Seed > 32 unique missing paths in MuiCache (each with FriendlyAppName + ApplicationCompany)
    // plus unquoted Startup path with spaces to test parallel batch + zero-alloc path extraction.
    let (mui_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache"
        ))
        .expect("create MuiCache");

    for i in 0..40 {
        let missing = format!(r"C:\__open_cleaner_batch_missing_{i}__\app_{i}.exe");
        mui_key
            .set_value(format!("{missing}.FriendlyAppName"), &"Missing")
            .expect("set FriendlyAppName");
        mui_key
            .set_value(format!("{missing}.ApplicationCompany"), &"Missing Corp")
            .expect("set ApplicationCompany");
    }
    mui_key
        .set_value(format!("{valid_exe}.FriendlyAppName"), &"Command Prompt")
        .expect("set valid MuiCache");
    drop(mui_key);

    let (run_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Run"
        ))
        .expect("create Run");
    run_key
        .set_value(
            "UnquotedSpaced",
            &r"C:\__open_cleaner_nonexistent_dir_999__\My App\launcher.exe --silent",
        )
        .expect("set unquoted spaced Run");
    drop(run_key);

    let analyzer = RegistryAnalyzer::with_prefix(&prefix);
    let dry = analyzer.execute(CleanMode::DryRun);
    assert_eq!(dry.items_scanned, 81);
    assert_eq!(dry.items_cleaned, 0);

    let clean = analyzer.execute(CleanMode::Standard);
    assert_eq!(clean.items_cleaned, 81);
    assert_eq!(clean.items_failed, 0);

    let post = analyzer.execute(CleanMode::DryRun);
    assert_eq!(post.items_scanned, 0);
}

#[test]
fn registry_backup_hklm_openwith_and_startup_manager_work() {
    use crate::modules::CleanerModule;
    use crate::modules::startup::{list_startup_items, set_startup_enabled};
    use std::fs;

    let prefix = format!(r"Software\OpenCleanerTestExt_{}", std::process::id());
    let _guard = RegistrySandboxGuard {
        prefix: prefix.clone(),
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(&prefix);

    let backup_dir =
        std::env::temp_dir().join(format!("open-cleaner-regbak-{}", std::process::id()));
    let _ = fs::remove_dir_all(&backup_dir);

    let missing_exe = r"C:\__open_cleaner_nonexistent_dir_999__\ghost.exe";
    let valid_exe = r"C:\Windows\System32\cmd.exe";

    // OpenWith broken handler
    let (ow_cmd, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Classes\Applications\ghost.exe\shell\open\command"
        ))
        .expect("create OpenWith");
    ow_cmd
        .set_value("", &format!("\"{missing_exe}\" \"%1\""))
        .expect("set OpenWith cmd");
    drop(ow_cmd);

    // HKLM mock FirewallRules (1 broken, 1 valid)
    let (fw_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules"
        ))
        .expect("create FirewallRules");
    fw_key
        .set_value(
            "BrokenRule",
            &format!("v2.30|Action=Allow|App={missing_exe}|Name=Ghost|"),
        )
        .expect("set BrokenRule");
    fw_key
        .set_value(
            "ValidRule",
            &format!("v2.30|Action=Allow|App={valid_exe}|Name=Cmd|"),
        )
        .expect("set ValidRule");
    drop(fw_key);

    // Startup Manager toggle in sandbox
    let (run_key, _) = hkcu
        .create_subkey(format!(
            r"{prefix}\Software\Microsoft\Windows\CurrentVersion\Run"
        ))
        .expect("create Run");
    run_key
        .set_value("SampleApp", &format!("\"{valid_exe}\""))
        .expect("set SampleApp");
    drop(run_key);

    let items_before = list_startup_items(&prefix);
    assert!(
        items_before
            .iter()
            .any(|i| i.name == "SampleApp" && i.enabled)
    );
    set_startup_enabled(&prefix, "SampleApp", false).expect("disable startup");
    let items_disabled = list_startup_items(&prefix);
    assert!(
        items_disabled
            .iter()
            .any(|i| i.name == "SampleApp" && !i.enabled)
    );
    set_startup_enabled(&prefix, "SampleApp", true).expect("enable startup");
    let items_enabled = list_startup_items(&prefix);
    assert!(
        items_enabled
            .iter()
            .any(|i| i.name == "SampleApp" && i.enabled)
    );

    // Clean with .reg backup enabled
    let analyzer = RegistryAnalyzer::with_prefix(&prefix).with_backup_dir(&backup_dir);
    let clean = analyzer.execute(CleanMode::Standard);
    assert_eq!(clean.items_cleaned, 2);
    assert_eq!(clean.items_failed, 0);

    // Verify .reg backup file was created and contains exported sections
    let reg_files: Vec<_> = fs::read_dir(&backup_dir)
        .expect("read backup dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("reg"))
        .collect();
    assert!(!reg_files.is_empty(), "Expected .reg backup file");
    let combined: String = reg_files
        .iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .collect();
    assert!(combined.contains("Windows Registry Editor Version 5.00"));
    assert!(combined.contains("BrokenRule"));

    let _ = fs::remove_dir_all(&backup_dir);
}
