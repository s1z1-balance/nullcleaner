use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

use super::CleanerModule;
use crate::core::ui::render_progress;
use crate::core::{CleanMode, ModuleReport};

/// Stack-allocated per-audit cache of drive root (`A:\`..`Z:\`) existence.
/// Avoids repeating `Path::new("C:\\").exists()` syscalls for every registry entry.
#[derive(Default)]
struct DriveCache {
    present: [Option<bool>; 26],
}

impl DriveCache {
    fn is_present(&mut self, path: &Path) -> bool {
        let Some(path_str) = path.to_str() else {
            return false;
        };
        let bytes = path_str.as_bytes();
        if bytes.len() >= 3 && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/') {
            let letter = bytes[0].to_ascii_uppercase();
            if letter.is_ascii_uppercase() {
                let idx = (letter - b'A') as usize;
                if let Some(cached) = self.present[idx] {
                    return cached;
                }
                let root_bytes = [letter, b':', b'\\'];
                let root = std::str::from_utf8(&root_bytes).unwrap_or("C:\\");
                let exists = Path::new(root).exists();
                self.present[idx] = Some(exists);
                return exists;
            }
        }
        false
    }
}

fn ends_with_exe_or_dll(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 4
        && (bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe")
            || bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".dll"))
}

fn check_paths_missing(paths: &[String]) -> Vec<bool> {
    if paths.len() < 32 {
        return paths.iter().map(|p| !Path::new(p).exists()).collect();
    }

    let missing: Vec<AtomicBool> = (0..paths.len()).map(|_| AtomicBool::new(false)).collect();
    let next_idx = AtomicUsize::new(0);
    let worker_count = paths.len().min(4);

    std::thread::scope(|s| {
        for _ in 0..worker_count {
            s.spawn(|| {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= paths.len() {
                        break;
                    }
                    if !Path::new(&paths[idx]).exists() {
                        missing[idx].store(true, Ordering::Relaxed);
                    }
                }
            });
        }
    });

    missing.into_iter().map(AtomicBool::into_inner).collect()
}

pub struct RegistryAnalyzer {
    root_prefix: Option<String>,
}

impl RegistryAnalyzer {
    pub fn new() -> Self {
        Self { root_prefix: None }
    }

    #[allow(dead_code)]
    pub fn with_prefix(prefix: impl Into<String>) -> Self {
        Self {
            root_prefix: Some(prefix.into()),
        }
    }

    fn key_path(&self, rel: &str) -> String {
        match &self.root_prefix {
            Some(prefix) => format!(r"{prefix}\{rel}"),
            None => rel.to_string(),
        }
    }

    /// Extracts clean executable path from a registry command string (stripping quotes and args)
    /// without intermediate `Vec`/`String` allocations.
    fn extract_file_path(raw: &str) -> Option<PathBuf> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }

        // Handle quoted paths: "C:\Program Files\App\app.exe" --arg
        if let Some(stripped) = trimmed.strip_prefix('"')
            && let Some(end_quote) = stripped.find('"')
        {
            let candidate = &stripped[..end_quote];
            let path = Path::new(candidate);
            if path.is_absolute() {
                return Some(path.to_path_buf());
            }
        }

        // Handle unquoted paths: scan whitespace boundaries for an executable extension prefix
        let mut i = 0;
        let len = trimmed.len();
        while i < len {
            while i < len {
                let Some(ch) = trimmed[i..].chars().next() else {
                    break;
                };
                if ch.is_whitespace() {
                    break;
                }
                i += ch.len_utf8();
            }

            let candidate = &trimmed[..i];
            if Path::new(candidate)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("exe")
                        || ext.eq_ignore_ascii_case("dll")
                        || ext.eq_ignore_ascii_case("bat")
                        || ext.eq_ignore_ascii_case("cmd")
                })
            {
                return Some(PathBuf::from(candidate));
            }

            while i < len {
                let Some(ch) = trimmed[i..].chars().next() else {
                    break;
                };
                if !ch.is_whitespace() {
                    break;
                }
                i += ch.len_utf8();
            }
        }

        let first = trimmed.split_whitespace().next().unwrap_or(trimmed);
        let path = Path::new(first);
        if path.is_absolute() {
            Some(path.to_path_buf())
        } else {
            None
        }
    }

    /// Checks whether a local drive letter exists before flagging a path as orphaned
    /// (prevents false positives for disconnected USB/network drives)
    #[allow(dead_code)]
    fn is_fixed_drive_present(path: &Path) -> bool {
        DriveCache::default().is_present(path)
    }

    /// 1. Audits App Paths in HKCU for uninstalled executables
    pub fn audit_app_paths(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let app_paths_subkey =
            self.key_path(r"Software\Microsoft\Windows\CurrentVersion\App Paths");
        let app_paths_key = match hkcu.open_subkey_with_flags(
            &app_paths_subkey,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) {
            Ok(k) => k,
            Err(_) => return,
        };

        let mut drive_cache = DriveCache::default();
        let mut exists_cache: HashMap<String, bool> = HashMap::new();
        let subkeys: Vec<String> = app_paths_key.enum_keys().filter_map(|k| k.ok()).collect();

        for subkey_name in subkeys {
            let default_val = app_paths_key
                .open_subkey_with_flags(&subkey_name, KEY_READ)
                .ok()
                .and_then(|sub| sub.get_value::<String, _>("").ok());

            if let Some(default_val) = default_val
                && let Some(exe_path) = Self::extract_file_path(&default_val)
                && drive_cache.is_present(&exe_path)
            {
                let key_lower = exe_path.to_string_lossy().to_ascii_lowercase();
                let exists = *exists_cache
                    .entry(key_lower)
                    .or_insert_with(|| exe_path.exists());
                if !exists {
                    let desc = format!(
                        "Broken App Path: {subkey_name} -> Missing: {}",
                        exe_path.display()
                    );
                    if mode.is_dry_run() {
                        report.record_scanned(PathBuf::from(&default_val), 1, desc);
                    } else {
                        match app_paths_key.delete_subkey_all(&subkey_name) {
                            Ok(()) => report.record_cleaned(PathBuf::from(&default_val), 1, desc),
                            Err(error) => report.record_failed(
                                PathBuf::from(&default_val),
                                1,
                                error.to_string(),
                                desc,
                            ),
                        }
                    }
                }
            }
        }
    }

    /// 2. Audits MuiCache entries in HKCU for deleted binaries.
    ///
    /// Deduplicates `.FriendlyAppName` / `.ApplicationCompany` path probes and runs large batches in parallel.
    pub fn audit_mui_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mui_path = self
            .key_path(r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache");
        let mui_key = match hkcu.open_subkey_with_flags(
            &mui_path,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) {
            Ok(k) => k,
            Err(_) => return,
        };

        let mut drive_cache = DriveCache::default();
        let mut unique_index: HashMap<String, usize> = HashMap::new();
        let mut unique_paths: Vec<String> = Vec::new();
        let mut candidates: Vec<(String, usize)> = Vec::new();

        for (name, _) in mui_key.enum_values().filter_map(|v| v.ok()) {
            let clean_name = if let Some(idx) = name.find(".ApplicationCompany") {
                &name[..idx]
            } else if let Some(idx) = name.find(".FriendlyAppName") {
                &name[..idx]
            } else {
                &name
            };

            if !ends_with_exe_or_dll(clean_name) {
                continue;
            }
            let path = Path::new(clean_name);
            if !path.is_absolute() || !drive_cache.is_present(path) {
                continue;
            }

            let norm = clean_name.to_ascii_lowercase();
            let path_idx = match unique_index.get(&norm) {
                Some(&idx) => idx,
                None => {
                    let idx = unique_paths.len();
                    unique_paths.push(clean_name.to_string());
                    unique_index.insert(norm, idx);
                    idx
                }
            };
            candidates.push((name, path_idx));
        }

        if candidates.is_empty() {
            return;
        }

        let missing = check_paths_missing(&unique_paths);

        for (val_name, path_idx) in candidates {
            if !missing[path_idx] {
                continue;
            }
            let exe_path = PathBuf::from(&unique_paths[path_idx]);
            let desc = format!("Orphaned MUI Cache Entry: {}", exe_path.display());
            if mode.is_dry_run() {
                report.record_scanned(exe_path, 1, desc);
            } else {
                match mui_key.delete_value(&val_name) {
                    Ok(()) => report.record_cleaned(exe_path, 1, desc),
                    Err(error) => report.record_failed(exe_path, 1, error.to_string(), desc),
                }
            }
        }
    }

    /// 3. Audits Run & RunOnce Startup keys in HKCU for missing program targets
    pub fn audit_startup_run(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut drive_cache = DriveCache::default();
        let mut exists_cache: HashMap<String, bool> = HashMap::new();

        for rel_path in [
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
        ] {
            let run_path = self.key_path(rel_path);
            let Ok(run_key) = hkcu.open_subkey_with_flags(
                &run_path,
                KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
            ) else {
                continue;
            };

            let values: Vec<(String, String)> = run_key
                .enum_values()
                .filter_map(|v| v.ok())
                .map(|(name, val)| (name, val.to_string()))
                .collect();

            for (val_name, cmd) in values {
                if let Some(exe_path) = Self::extract_file_path(&cmd)
                    && drive_cache.is_present(&exe_path)
                {
                    let key_lower = exe_path.to_string_lossy().to_ascii_lowercase();
                    let exists = *exists_cache
                        .entry(key_lower)
                        .or_insert_with(|| exe_path.exists());
                    if !exists {
                        let desc = format!(
                            "Broken Startup Item: '{val_name}' -> Missing: {}",
                            exe_path.display()
                        );
                        if mode.is_dry_run() {
                            report.record_scanned(exe_path, 1, desc);
                        } else {
                            match run_key.delete_value(&val_name) {
                                Ok(()) => report.record_cleaned(exe_path, 1, desc),
                                Err(error) => {
                                    report.record_failed(exe_path, 1, error.to_string(), desc)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// 4. Audits Program Compatibility Assistant (AppCompatFlags Store & Layers) for deleted executables
    pub fn audit_appcompat_store(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut drive_cache = DriveCache::default();

        for rel_path in [
            r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
            r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
        ] {
            let subkey_path = self.key_path(rel_path);
            let Ok(compat_key) = hkcu.open_subkey_with_flags(
                &subkey_path,
                KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
            ) else {
                continue;
            };

            let candidates: Vec<String> = compat_key
                .enum_values()
                .filter_map(|v| v.ok().map(|(name, _)| name))
                .filter(|name| {
                    let path = Path::new(name);
                    path.is_absolute() && drive_cache.is_present(path)
                })
                .collect();

            if candidates.is_empty() {
                continue;
            }

            let missing = check_paths_missing(&candidates);
            for (val_name, is_missing) in candidates.into_iter().zip(missing) {
                if !is_missing {
                    continue;
                }
                let path = PathBuf::from(&val_name);
                let desc = format!("Orphaned AppCompat Record: {}", path.display());
                if mode.is_dry_run() {
                    report.record_scanned(path, 1, desc);
                } else {
                    match compat_key.delete_value(&val_name) {
                        Ok(()) => report.record_cleaned(path, 1, desc),
                        Err(error) => report.record_failed(path, 1, error.to_string(), desc),
                    }
                }
            }
        }
    }

    /// 5. Audits Windows Run Dialog (Win+R RunMRU) & Explorer TypedPaths history
    pub fn audit_run_mru(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for (rel_path, label) in [
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU",
                "Explorer RunMRU Command Entry",
            ),
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths",
                "Explorer TypedPaths Address Entry",
            ),
        ] {
            let subkey_path = self.key_path(rel_path);
            let Ok(mru_key) = hkcu.open_subkey_with_flags(
                &subkey_path,
                KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
            ) else {
                continue;
            };

            if mode.is_dry_run() {
                for (val_name, _) in mru_key.enum_values().filter_map(|v| v.ok()) {
                    if val_name.is_empty() {
                        continue;
                    }
                    let key_display = PathBuf::from(format!("HKCU\\{subkey_path}\\{val_name}"));
                    report.record_scanned(key_display, 1, label);
                }
            } else {
                let val_names: Vec<String> = mru_key
                    .enum_values()
                    .filter_map(|v| v.ok().map(|(name, _)| name))
                    .filter(|name| !name.is_empty())
                    .collect();

                for val_name in val_names {
                    let key_display = PathBuf::from(format!("HKCU\\{subkey_path}\\{val_name}"));
                    match mru_key.delete_value(&val_name) {
                        Ok(()) => report.record_cleaned(key_display, 1, label),
                        Err(error) => {
                            report.record_failed(key_display, 1, error.to_string(), label)
                        }
                    }
                }
            }
        }
    }

    /// 6. Audits Common Dialog OpenSavePidlMRU & LastVisitedPidlMRU history
    pub fn audit_opensave_mru(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // LastVisitedPidlMRU has direct values
        let last_visited_path = self.key_path(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\LastVisitedPidlMRU",
        );
        if let Ok(lv_key) = hkcu.open_subkey_with_flags(
            &last_visited_path,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) {
            let desc = "ComDlg32 LastVisitedPidlMRU Entry";
            if mode.is_dry_run() {
                for (val_name, _) in lv_key.enum_values().filter_map(|v| v.ok()) {
                    if val_name.is_empty() {
                        continue;
                    }
                    let key_display =
                        PathBuf::from(format!("HKCU\\{last_visited_path}\\{val_name}"));
                    report.record_scanned(key_display, 1, desc);
                }
            } else {
                let val_names: Vec<String> = lv_key
                    .enum_values()
                    .filter_map(|v| v.ok().map(|(name, _)| name))
                    .filter(|name| !name.is_empty())
                    .collect();

                for val_name in val_names {
                    let key_display =
                        PathBuf::from(format!("HKCU\\{last_visited_path}\\{val_name}"));
                    match lv_key.delete_value(&val_name) {
                        Ok(()) => report.record_cleaned(key_display, 1, desc),
                        Err(error) => report.record_failed(key_display, 1, error.to_string(), desc),
                    }
                }
            }
        }

        // OpenSavePidlMRU organizes values under extension subkeys (*, pdf, zip, etc.)
        let opensave_path = self.key_path(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\OpenSavePidlMRU",
        );
        if let Ok(os_key) = hkcu.open_subkey_with_flags(&opensave_path, KEY_READ) {
            let flags = KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 };
            let ext_subkeys: Vec<String> = os_key.enum_keys().filter_map(|k| k.ok()).collect();
            for ext in ext_subkeys {
                let Ok(sub) = os_key.open_subkey_with_flags(&ext, flags) else {
                    continue;
                };
                let desc = "ComDlg32 OpenSavePidlMRU Entry";
                if mode.is_dry_run() {
                    for (val_name, _) in sub.enum_values().filter_map(|v| v.ok()) {
                        if val_name.is_empty() {
                            continue;
                        }
                        let key_display =
                            PathBuf::from(format!("HKCU\\{opensave_path}\\{ext}\\{val_name}"));
                        report.record_scanned(key_display, 1, desc);
                    }
                } else {
                    let val_names: Vec<String> = sub
                        .enum_values()
                        .filter_map(|v| v.ok().map(|(name, _)| name))
                        .filter(|name| !name.is_empty())
                        .collect();
                    for val_name in val_names {
                        let key_display =
                            PathBuf::from(format!("HKCU\\{opensave_path}\\{ext}\\{val_name}"));
                        match sub.delete_value(&val_name) {
                            Ok(()) => report.record_cleaned(key_display, 1, desc),
                            Err(error) => {
                                report.record_failed(key_display, 1, error.to_string(), desc)
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn clean_target(
        &self,
        target_id: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) -> bool {
        match target_id {
            "reg_app_paths" => {
                self.audit_app_paths(mode, report);
                true
            }
            "reg_mui_cache" => {
                self.audit_mui_cache(mode, report);
                true
            }
            "reg_startup" => {
                self.audit_startup_run(mode, report);
                true
            }
            "reg_appcompat_store" => {
                self.audit_appcompat_store(mode, report);
                true
            }
            "reg_run_mru" => {
                self.audit_run_mru(mode, report);
                true
            }
            "reg_opensave_mru" => {
                self.audit_opensave_mru(mode, report);
                true
            }
            _ => false,
        }
    }
}

impl CleanerModule for RegistryAnalyzer {
    fn id(&self) -> u32 {
        3
    }

    fn name(&self) -> &'static str {
        "Registry Analyzer & Verifier"
    }

    fn description(&self) -> &'static str {
        "Strict verification of orphaned App Paths, MuiCache, Startup Run, AppCompat Store, and Explorer MRU keys"
    }

    fn targets_summary(&self) -> &'static str {
        "HKCU App Paths, MuiCache, Startup Run, AppCompat Store, RunMRU/TypedPaths, ComDlg32 OpenSavePidlMRU"
    }

    fn safety_level(&self) -> &'static str {
        "GUARDED // STRICT DISK PATH VERIFICATION"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let targets = [
            ("reg_app_paths", "Auditing Application Paths (App Paths)"),
            ("reg_mui_cache", "Auditing Shell MuiCache Entries"),
            (
                "reg_startup",
                "Auditing Startup Program Commands (Run / RunOnce)",
            ),
            (
                "reg_appcompat_store",
                "Auditing Program Compatibility Assistant Store",
            ),
            (
                "reg_run_mru",
                "Auditing Explorer RunMRU & TypedPaths History",
            ),
            (
                "reg_opensave_mru",
                "Auditing ComDlg32 OpenSave & LastVisited MRU",
            ),
        ];

        let total = targets.len();
        let next_idx = AtomicUsize::new(0);
        let done_count = AtomicUsize::new(0);
        let locals = Mutex::new(Vec::with_capacity(total));
        let mod_name = self.name();

        std::thread::scope(|s| {
            for _ in 0..total {
                s.spawn(|| {
                    let mut local = ModuleReport::new(mod_name);
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= total {
                            break;
                        }
                        let (tid, label) = targets[idx];
                        self.clean_target(tid, mode, &mut local);
                        let completed = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                        render_progress(label, completed, total);
                    }
                    if let Ok(mut guard) = locals.lock() {
                        guard.push(local);
                    }
                });
            }
        });

        if let Ok(results) = locals.into_inner() {
            for local in results {
                report.merge(local);
            }
        }

        report.duration_ms = start_time.elapsed().as_millis();
        report
    }
}
