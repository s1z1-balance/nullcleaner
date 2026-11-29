use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_EXPAND_SZ, REG_SZ,
};
use winreg::{RegKey, RegValue};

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

/// Collects deleted registry entries and exports a valid Windows `.reg` v5.00 backup file.
#[derive(Default)]
pub struct RegistryBackup {
    sections: BTreeMap<String, Vec<(String, RegValue<'static>)>>,
}

impl RegistryBackup {
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn record_value(&mut self, full_key_path: &str, value_name: &str, value: RegValue<'_>) {
        let owned = RegValue {
            bytes: std::borrow::Cow::Owned(value.bytes.into_owned()),
            vtype: value.vtype,
        };
        self.sections
            .entry(full_key_path.to_string())
            .or_default()
            .push((value_name.to_string(), owned));
    }

    pub fn record_subkey(&mut self, full_key_path: &str, key: &RegKey) {
        let mut owned_vals = Vec::new();
        for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
            let owned = RegValue {
                bytes: std::borrow::Cow::Owned(val.bytes.into_owned()),
                vtype: val.vtype,
            };
            owned_vals.push((name, owned));
        }
        self.sections
            .entry(full_key_path.to_string())
            .or_default()
            .extend(owned_vals);
        if let Ok(subkeys) = key.enum_keys().collect::<Result<Vec<_>, _>>() {
            for sub_name in subkeys {
                if let Ok(sub) = key.open_subkey_with_flags(&sub_name, KEY_READ) {
                    self.record_subkey(&format!(r"{full_key_path}\{sub_name}"), &sub);
                }
            }
        }
    }

    pub fn to_reg_string(&self) -> String {
        let mut out = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
        for (section, values) in &self.sections {
            out.push('[');
            out.push_str(section);
            out.push_str("]\r\n");
            for (name, val) in values {
                if name.is_empty() {
                    out.push('@');
                } else {
                    out.push('"');
                    out.push_str(&escape_reg_string(name));
                    out.push('"');
                }
                out.push('=');
                out.push_str(&format_reg_value(val));
                out.push_str("\r\n");
            }
            out.push_str("\r\n");
        }
        out
    }

    pub fn write_to_dir(&self, dir: &Path) -> io::Result<Option<PathBuf>> {
        if self.is_empty() {
            return Ok(None);
        }
        static BACKUP_SEQ: AtomicUsize = AtomicUsize::new(0);
        fs::create_dir_all(dir)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_path = dir.join(format!(
            "registry_backup_{stamp}_{}_{seq}.reg",
            std::process::id()
        ));
        fs::write(&file_path, self.to_reg_string())?;
        Ok(Some(file_path))
    }
}

fn escape_reg_string(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            c => escaped.push(c),
        }
    }
    escaped
}

fn format_reg_value(val: &RegValue) -> String {
    match val.vtype {
        REG_SZ => {
            let text = val.to_string();
            format!("\"{}\"", escape_reg_string(&text))
        }
        REG_DWORD if val.bytes.len() >= 4 => {
            let num = u32::from_le_bytes([val.bytes[0], val.bytes[1], val.bytes[2], val.bytes[3]]);
            format!("dword:{num:08x}")
        }
        REG_EXPAND_SZ => {
            let hex = val
                .bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(",");
            format!("hex(2):{hex}")
        }
        _ => {
            let hex = val
                .bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(",");
            format!("hex:{hex}")
        }
    }
}

pub fn default_registry_backup_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("nullcleaner").join("backups"))
}

fn is_elevated() -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    hklm.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion", KEY_SET_VALUE)
        .is_ok()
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
    backup_dir: Option<PathBuf>,
}

impl RegistryAnalyzer {
    pub fn new() -> Self {
        Self {
            root_prefix: None,
            backup_dir: None,
        }
    }

    #[cfg(test)]
    pub fn with_prefix(prefix: impl Into<String>) -> Self {
        Self {
            root_prefix: Some(prefix.into()),
            backup_dir: None,
        }
    }

    pub fn with_backup_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.backup_dir = Some(dir.into());
        self
    }

    fn key_path(&self, rel: &str) -> String {
        match &self.root_prefix {
            Some(prefix) => format!(r"{prefix}\{rel}"),
            None => rel.to_string(),
        }
    }

    fn flush_backup(&self, backup: &RegistryBackup) {
        if let Some(dir) = &self.backup_dir {
            let _ = backup.write_to_dir(dir);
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

    /// 1. Audits App Paths in HKCU for uninstalled executables
    pub fn audit_app_paths(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut backup = self.backup_dir.as_ref().map(|_| RegistryBackup::default());
        self.audit_app_paths_inner(
            &RegKey::predef(HKEY_CURRENT_USER),
            "HKEY_CURRENT_USER",
            &self.key_path(r"Software\Microsoft\Windows\CurrentVersion\App Paths"),
            mode,
            report,
            backup.as_mut(),
        );
        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    fn audit_app_paths_inner(
        &self,
        root: &RegKey,
        hive_name: &str,
        app_paths_subkey: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
        mut backup: Option<&mut RegistryBackup>,
    ) {
        let app_paths_key = match root.open_subkey_with_flags(
            app_paths_subkey,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) {
            Ok(k) => k,
            Err(_) => return,
        };

        let mut drive_cache = DriveCache::default();
        let mut exists_cache: HashMap<String, bool> = HashMap::new();
        let subkeys: Vec<String> = app_paths_key.enum_keys().filter_map(|k| k.ok()).collect();

        for subkey_name in subkeys {
            let Ok(sub) = app_paths_key.open_subkey_with_flags(&subkey_name, KEY_READ) else {
                continue;
            };
            let Some(default_val) = sub.get_value::<String, _>("").ok() else {
                continue;
            };

            if let Some(exe_path) = Self::extract_file_path(&default_val)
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
                        if let Some(ref mut b) = backup {
                            b.record_subkey(
                                &format!(r"{hive_name}\{app_paths_subkey}\{subkey_name}"),
                                &sub,
                            );
                        }
                        drop(sub);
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
        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };
        let full_key = format!(r"HKEY_CURRENT_USER\{mui_path}");

        for (val_name, path_idx) in candidates {
            if !missing[path_idx] {
                continue;
            }
            let exe_path = PathBuf::from(&unique_paths[path_idx]);
            let desc = format!("Orphaned MUI Cache Entry: {}", exe_path.display());
            if mode.is_dry_run() {
                report.record_scanned(exe_path, 1, desc);
            } else {
                if let Some(ref mut b) = backup
                    && let Ok(reg_val) = mui_key.get_raw_value(&val_name)
                {
                    b.record_value(&full_key, &val_name, reg_val);
                }
                match mui_key.delete_value(&val_name) {
                    Ok(()) => report.record_cleaned(exe_path, 1, desc),
                    Err(error) => report.record_failed(exe_path, 1, error.to_string(), desc),
                }
            }
        }

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    /// 3. Audits Run & RunOnce Startup keys in HKCU for missing program targets
    pub fn audit_startup_run(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut backup = self.backup_dir.as_ref().map(|_| RegistryBackup::default());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for rel_path in [
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
        ] {
            let run_path = self.key_path(rel_path);
            self.audit_startup_run_inner(
                &hkcu,
                "HKEY_CURRENT_USER",
                &run_path,
                mode,
                report,
                backup.as_mut(),
            );
        }
        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    fn audit_startup_run_inner(
        &self,
        root: &RegKey,
        hive_name: &str,
        run_path: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
        mut backup: Option<&mut RegistryBackup>,
    ) {
        let Ok(run_key) = root.open_subkey_with_flags(
            run_path,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) else {
            return;
        };

        let mut drive_cache = DriveCache::default();
        let mut exists_cache: HashMap<String, bool> = HashMap::new();
        let full_key = format!(r"{hive_name}\{run_path}");

        let values: Vec<(String, RegValue)> =
            run_key.enum_values().filter_map(|v| v.ok()).collect();
        for (val_name, reg_val) in values {
            let cmd = reg_val.to_string();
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
                        if let Some(ref mut b) = backup {
                            b.record_value(&full_key, &val_name, reg_val);
                        }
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

    /// 4. Audits Program Compatibility Assistant (AppCompatFlags Store & Layers) for deleted executables
    pub fn audit_appcompat_store(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut drive_cache = DriveCache::default();
        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };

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
            let full_key = format!(r"HKEY_CURRENT_USER\{subkey_path}");

            for (val_name, is_missing) in candidates.into_iter().zip(missing) {
                if !is_missing {
                    continue;
                }
                let path = PathBuf::from(&val_name);
                let desc = format!("Orphaned AppCompat Record: {}", path.display());
                if mode.is_dry_run() {
                    report.record_scanned(path, 1, desc);
                } else {
                    if let Some(ref mut b) = backup
                        && let Ok(reg_val) = compat_key.get_raw_value(&val_name)
                    {
                        b.record_value(&full_key, &val_name, reg_val);
                    }
                    match compat_key.delete_value(&val_name) {
                        Ok(()) => report.record_cleaned(path, 1, desc),
                        Err(error) => report.record_failed(path, 1, error.to_string(), desc),
                    }
                }
            }
        }

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    /// 5. Audits Windows Run Dialog (Win+R RunMRU) & Explorer TypedPaths history
    pub fn audit_run_mru(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };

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
                let full_key = format!(r"HKEY_CURRENT_USER\{subkey_path}");
                let values: Vec<(String, RegValue)> = mru_key
                    .enum_values()
                    .filter_map(|v| v.ok())
                    .filter(|(name, _)| !name.is_empty())
                    .collect();

                for (val_name, reg_val) in values {
                    let key_display = PathBuf::from(format!("HKCU\\{subkey_path}\\{val_name}"));
                    if let Some(ref mut b) = backup {
                        b.record_value(&full_key, &val_name, reg_val);
                    }
                    match mru_key.delete_value(&val_name) {
                        Ok(()) => report.record_cleaned(key_display, 1, label),
                        Err(error) => {
                            report.record_failed(key_display, 1, error.to_string(), label)
                        }
                    }
                }
            }
        }

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    /// 6. Audits Common Dialog OpenSavePidlMRU & LastVisitedPidlMRU history
    pub fn audit_opensave_mru(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };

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
                let full_key = format!(r"HKEY_CURRENT_USER\{last_visited_path}");
                let values: Vec<(String, RegValue)> = lv_key
                    .enum_values()
                    .filter_map(|v| v.ok())
                    .filter(|(name, _)| !name.is_empty())
                    .collect();

                for (val_name, reg_val) in values {
                    let key_display =
                        PathBuf::from(format!("HKCU\\{last_visited_path}\\{val_name}"));
                    if let Some(ref mut b) = backup {
                        b.record_value(&full_key, &val_name, reg_val);
                    }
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
                    let full_key = format!(r"HKEY_CURRENT_USER\{opensave_path}\{ext}");
                    let values: Vec<(String, RegValue)> = sub
                        .enum_values()
                        .filter_map(|v| v.ok())
                        .filter(|(name, _)| !name.is_empty())
                        .collect();
                    for (val_name, reg_val) in values {
                        let key_display =
                            PathBuf::from(format!("HKCU\\{opensave_path}\\{ext}\\{val_name}"));
                        if let Some(ref mut b) = backup {
                            b.record_value(&full_key, &val_name, reg_val);
                        }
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

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    /// 7. Audits `Software\Classes\Applications\<app>\shell\open\command` for broken OpenWith handlers.
    pub fn audit_open_with_classes(&self, mode: CleanMode, report: &mut ModuleReport) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let apps_path = self.key_path(r"Software\Classes\Applications");
        let Ok(apps_key) = hkcu.open_subkey_with_flags(
            &apps_path,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) else {
            return;
        };

        let mut drive_cache = DriveCache::default();
        let mut exists_cache: HashMap<String, bool> = HashMap::new();
        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };

        let subkeys: Vec<String> = apps_key.enum_keys().filter_map(|k| k.ok()).collect();
        for app_name in subkeys {
            let Ok(app_sub) = apps_key.open_subkey_with_flags(&app_name, KEY_READ) else {
                continue;
            };
            let Ok(cmd_sub) = app_sub.open_subkey_with_flags(r"shell\open\command", KEY_READ)
            else {
                continue;
            };
            let Ok(cmd_raw) = cmd_sub.get_value::<String, _>("") else {
                continue;
            };

            if let Some(exe_path) = Self::extract_file_path(&cmd_raw)
                && drive_cache.is_present(&exe_path)
            {
                let key_lower = exe_path.to_string_lossy().to_ascii_lowercase();
                let exists = *exists_cache
                    .entry(key_lower)
                    .or_insert_with(|| exe_path.exists());
                if !exists {
                    let desc = format!(
                        "Broken OpenWith Application: {app_name} -> Missing: {}",
                        exe_path.display()
                    );
                    if mode.is_dry_run() {
                        report.record_scanned(exe_path, 1, desc);
                    } else {
                        if let Some(ref mut b) = backup {
                            b.record_subkey(
                                &format!(r"HKEY_CURRENT_USER\{apps_path}\{app_name}"),
                                &app_sub,
                            );
                        }
                        drop(cmd_sub);
                        drop(app_sub);
                        match apps_key.delete_subkey_all(&app_name) {
                            Ok(()) => report.record_cleaned(exe_path, 1, desc),
                            Err(error) => {
                                report.record_failed(exe_path, 1, error.to_string(), desc)
                            }
                        }
                    }
                }
            }
        }

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    /// 8. Audits HKLM App Paths, Run/RunOnce, and Windows Firewall Rules (requires elevation on live host).
    pub fn audit_hklm_targets(&self, mode: CleanMode, report: &mut ModuleReport) {
        let (root, hive_name, app_paths, run_rel, run_once_rel, fw_rel) = match &self.root_prefix {
            Some(prefix) => (
                RegKey::predef(HKEY_CURRENT_USER),
                "HKEY_CURRENT_USER",
                format!(r"{prefix}\HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths"),
                format!(r"{prefix}\HKLM\Software\Microsoft\Windows\CurrentVersion\Run"),
                format!(r"{prefix}\HKLM\Software\Microsoft\Windows\CurrentVersion\RunOnce"),
                format!(
                    r"{prefix}\HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules"
                ),
            ),
            None => {
                if !mode.is_dry_run() && !is_elevated() {
                    return;
                }
                (
                    RegKey::predef(HKEY_LOCAL_MACHINE),
                    "HKEY_LOCAL_MACHINE",
                    r"Software\Microsoft\Windows\CurrentVersion\App Paths".to_string(),
                    r"Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
                    r"Software\Microsoft\Windows\CurrentVersion\RunOnce".to_string(),
                    r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules".to_string(),
                )
            }
        };

        let mut backup = if !mode.is_dry_run() {
            self.backup_dir.as_ref().map(|_| RegistryBackup::default())
        } else {
            None
        };

        self.audit_app_paths_inner(&root, hive_name, &app_paths, mode, report, backup.as_mut());
        self.audit_startup_run_inner(&root, hive_name, &run_rel, mode, report, backup.as_mut());
        self.audit_startup_run_inner(
            &root,
            hive_name,
            &run_once_rel,
            mode,
            report,
            backup.as_mut(),
        );

        // Audit orphaned FirewallRules entries referencing missing App=<path>
        if let Ok(fw_key) = root.open_subkey_with_flags(
            &fw_rel,
            KEY_READ | if !mode.is_dry_run() { KEY_WRITE } else { 0 },
        ) {
            let mut drive_cache = DriveCache::default();
            let mut candidates: Vec<(String, RegValue, String)> = Vec::new();
            for (val_name, reg_val) in fw_key.enum_values().filter_map(|v| v.ok()) {
                let rule_str = reg_val.to_string();
                if let Some(app_pos) = rule_str.find("App=") {
                    let after = &rule_str[app_pos + 4..];
                    let app_path_str = after.split('|').next().unwrap_or("").trim();
                    if !app_path_str.is_empty() && !app_path_str.contains('%') {
                        let p = Path::new(app_path_str);
                        if p.is_absolute() && drive_cache.is_present(p) {
                            candidates.push((val_name, reg_val, app_path_str.to_string()));
                        }
                    }
                }
            }

            if !candidates.is_empty() {
                let paths: Vec<String> = candidates.iter().map(|(_, _, p)| p.clone()).collect();
                let missing = check_paths_missing(&paths);
                let full_key = format!(r"{hive_name}\{fw_rel}");

                for ((val_name, reg_val, app_path_str), is_missing) in
                    candidates.into_iter().zip(missing)
                {
                    if !is_missing {
                        continue;
                    }
                    let p = PathBuf::from(&app_path_str);
                    let desc =
                        format!("Orphaned Firewall Rule: '{val_name}' -> Missing: {app_path_str}");
                    if mode.is_dry_run() {
                        report.record_scanned(p, 1, desc);
                    } else {
                        if let Some(ref mut b) = backup {
                            b.record_value(&full_key, &val_name, reg_val);
                        }
                        match fw_key.delete_value(&val_name) {
                            Ok(()) => report.record_cleaned(p, 1, desc),
                            Err(error) => report.record_failed(p, 1, error.to_string(), desc),
                        }
                    }
                }
            }
        }

        if let Some(ref b) = backup {
            self.flush_backup(b);
        }
    }

    pub fn audit_context_menu(&self, mode: CleanMode, report: &mut ModuleReport) {
        const CLASSES: [&str; 6] = [
            "*",
            "AllFilesystemObjects",
            "Directory",
            r"Directory\Background",
            "Drive",
            "Folder",
        ];
        let mut drives = DriveCache::default();
        let mut backup = self.backup_dir.as_ref().map(|_| RegistryBackup::default());
        let user_base = self.key_path(r"Software\Classes");
        let machine_base = self
            .root_prefix
            .as_ref()
            .map(|p| format!(r"{p}\HKLM\Software\Classes"))
            .unwrap_or_else(|| r"Software\Classes".to_string());
        let machine_root = if self.root_prefix.is_some() {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };
        for (root, hive, base) in [
            (
                RegKey::predef(HKEY_CURRENT_USER),
                "HKEY_CURRENT_USER",
                &user_base,
            ),
            (
                if self.root_prefix.is_some() {
                    RegKey::predef(HKEY_CURRENT_USER)
                } else {
                    RegKey::predef(HKEY_LOCAL_MACHINE)
                },
                if self.root_prefix.is_some() {
                    "HKEY_CURRENT_USER"
                } else {
                    "HKEY_LOCAL_MACHINE"
                },
                &machine_base,
            ),
        ] {
            for class in CLASSES {
                let path = format!(r"{base}\{class}\shell");
                let Ok(shell) = root.open_subkey_with_flags(
                    &path,
                    KEY_READ | if mode.is_dry_run() { 0 } else { KEY_WRITE },
                ) else {
                    continue;
                };
                for name in shell.enum_keys().filter_map(Result::ok).collect::<Vec<_>>() {
                    let Ok(entry) = shell.open_subkey_with_flags(&name, KEY_READ) else {
                        continue;
                    };
                    let Ok(command) = entry.open_subkey_with_flags("command", KEY_READ) else {
                        continue;
                    };
                    let Ok(raw) = command.get_value::<String, _>("") else {
                        continue;
                    };
                    let Some(exe) = Self::extract_file_path(&raw) else {
                        continue;
                    };
                    if !drives.is_present(&exe) || exe.exists() {
                        continue;
                    }
                    let desc = format!("Broken context menu: {name} -> missing: {}", exe.display());
                    if mode.is_dry_run() {
                        report.record_scanned(exe, 1, desc);
                    } else {
                        if let Some(ref mut backup) = backup {
                            backup.record_subkey(&format!(r"{hive}\{path}\{name}"), &entry);
                        }
                        drop(command);
                        drop(entry);
                        match shell.delete_subkey_all(&name) {
                            Ok(()) => report.record_cleaned(exe, 1, desc),
                            Err(error) => report.record_failed(exe, 1, error.to_string(), desc),
                        }
                    }
                }
            }
            for class in CLASSES {
                let path = format!(r"{base}\{class}\shellex\ContextMenuHandlers");
                let Ok(handlers) = root.open_subkey_with_flags(
                    &path,
                    KEY_READ | if mode.is_dry_run() { 0 } else { KEY_WRITE },
                ) else {
                    continue;
                };
                for name in handlers
                    .enum_keys()
                    .filter_map(Result::ok)
                    .collect::<Vec<_>>()
                {
                    let Ok(entry) = handlers.open_subkey_with_flags(&name, KEY_READ) else {
                        continue;
                    };
                    let clsid = entry
                        .get_value::<String, _>("")
                        .unwrap_or_else(|_| name.clone());
                    let clsid = clsid.trim();
                    if clsid.len() != 38
                        || !clsid.starts_with('{')
                        || !clsid.ends_with('}')
                        || !clsid[1..37]
                            .chars()
                            .all(|c| c.is_ascii_hexdigit() || c == '-')
                    {
                        continue;
                    }
                    let user_result = RegKey::predef(HKEY_CURRENT_USER)
                        .open_subkey_with_flags(format!(r"{user_base}\CLSID\{clsid}"), KEY_READ);
                    let machine_result = machine_root
                        .open_subkey_with_flags(format!(r"{machine_base}\CLSID\{clsid}"), KEY_READ);
                    if !matches!(user_result, Err(ref e) if e.kind() == io::ErrorKind::NotFound)
                        || !matches!(machine_result, Err(ref e) if e.kind() == io::ErrorKind::NotFound)
                    {
                        continue;
                    }
                    let display = PathBuf::from(format!(r"{hive}\{path}\{name}"));
                    let desc = format!("Context menu handler references missing class: {clsid}");
                    if mode.is_dry_run() {
                        report.record_scanned(display, 1, desc);
                    } else {
                        if let Some(ref mut backup) = backup {
                            backup.record_subkey(&format!(r"{hive}\{path}\{name}"), &entry);
                        }
                        drop(entry);
                        match handlers.delete_subkey_all(&name) {
                            Ok(()) => report.record_cleaned(display, 1, desc),
                            Err(error) => report.record_failed(display, 1, error.to_string(), desc),
                        }
                    }
                }
            }
        }
        if let Some(ref backup) = backup {
            self.flush_backup(backup);
        }
    }

    pub fn clean_target(
        &self,
        target_id: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) -> bool {
        match target_id {
            "reg_app_paths" => self.audit_app_paths(mode, report),
            "reg_mui_cache" => self.audit_mui_cache(mode, report),
            "reg_startup" => self.audit_startup_run(mode, report),
            "reg_appcompat_store" => self.audit_appcompat_store(mode, report),
            "reg_run_mru" => self.audit_run_mru(mode, report),
            "reg_opensave_mru" => self.audit_opensave_mru(mode, report),
            "reg_open_with" => self.audit_open_with_classes(mode, report),
            "reg_context_menu" => self.audit_context_menu(mode, report),
            "reg_hklm_system" => self.audit_hklm_targets(mode, report),
            _ => return false,
        }
        true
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
        "Strict verification of orphaned App Paths, MuiCache, Startup Run, AppCompat Store, OpenWith, HKLM Firewall/Startup, and MRU keys"
    }

    fn targets_summary(&self) -> &'static str {
        "HKCU/HKLM App Paths, MuiCache, Startup Run, AppCompat Store, OpenWith, FirewallRules, MRU"
    }

    fn safety_level(&self) -> &'static str {
        "GUARDED // STRICT DISK PATH VERIFICATION + .REG BACKUP"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let targets = [
            ("reg_app_paths", "Auditing Application Paths (App Paths)"),
            ("reg_mui_cache", "Auditing Shell MuiCache Entries"),
            ("reg_context_menu", "Auditing Context Menu Commands"),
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
            (
                "reg_open_with",
                "Auditing OpenWith Application Shell Handlers",
            ),
            (
                "reg_hklm_system",
                "Auditing HKLM App Paths, Run & Firewall Rules",
            ),
        ];

        let total = targets.len();
        let next_idx = AtomicUsize::new(0);
        let done_count = AtomicUsize::new(0);
        let locals = Mutex::new(Vec::with_capacity(total));
        let mod_name = self.name();

        std::thread::scope(|s| {
            for _ in 0..total.min(6) {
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
