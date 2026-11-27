use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::CleanerModule;
use crate::core::cleaner::{
    CleanResult, clean_directory_contents, clean_directory_contents_parallel, secure_delete_file,
};
use crate::core::ui::render_progress;
use crate::core::{CleanMode, ModuleReport};

pub struct BrowserPrivacyEraser;

fn is_plain_dir_entry(entry: &fs::DirEntry) -> bool {
    let Ok(meta) = entry.metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    #[cfg(not(windows))]
    if meta.file_type().is_symlink() {
        return false;
    }
    meta.file_type().is_dir()
}

impl BrowserPrivacyEraser {
    pub fn new() -> Self {
        Self
    }

    fn get_env_path(var_name: &str) -> Option<PathBuf> {
        env::var_os(var_name).map(PathBuf::from)
    }

    fn is_chromium_profile_name(name: &str) -> bool {
        name == "Default"
            || name == "Guest Profile"
            || name == "System Profile"
            || name.starts_with("Profile ")
    }

    fn chromium_profiles(profile_root: &Path) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(profile_root) else {
            return Vec::new();
        };

        let mut profiles = Vec::new();
        let mut has_flat_markers = false;

        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if Self::is_chromium_profile_name(name) && is_plain_dir_entry(&entry) {
                profiles.push(entry.path());
            } else if name == "Cache" || name == "Network" || name == "History" {
                has_flat_markers = true;
            }
        }

        // Support flat profile roots (e.g., older Opera / Opera GX layouts)
        if profiles.is_empty() && has_flat_markers {
            profiles.push(profile_root.to_path_buf());
        }
        profiles
    }

    fn collect_chromium_profile_cache_dirs(
        profile: &Path,
        desc_prefix: &str,
        out: &mut Vec<(PathBuf, String)>,
    ) {
        let Ok(entries) = fs::read_dir(profile) else {
            return;
        };
        for entry in entries.flatten() {
            if !is_plain_dir_entry(&entry) {
                continue;
            }
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if matches!(
                name,
                "Cache"
                    | "System Cache"
                    | "Code Cache"
                    | "GPUCache"
                    | "DawnGraphiteCache"
                    | "DawnWebGPUCache"
                    | "Media Cache"
                    | "GrShaderCache"
                    | "ShaderCache"
            ) {
                out.push((entry.path(), format!("{desc_prefix} - {name}")));
            } else if name == "Service Worker" {
                let sw = entry.path();
                out.push((
                    sw.join("CacheStorage"),
                    format!("{desc_prefix} - Service Worker\\CacheStorage"),
                ));
                out.push((
                    sw.join("ScriptCache"),
                    format!("{desc_prefix} - Service Worker\\ScriptCache"),
                ));
            }
        }
    }

    pub fn clean_chromium_caches(
        &self,
        profile_root: &Path,
        browser_name: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) {
        let Ok(entries) = fs::read_dir(profile_root) else {
            return;
        };

        let mut cache_jobs: Vec<(PathBuf, String)> = Vec::new();
        let mut profiles: Vec<PathBuf> = Vec::new();
        let mut has_flat_markers = false;

        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let is_dir = is_plain_dir_entry(&entry);
            if is_dir
                && matches!(
                    name,
                    "GrShaderCache"
                        | "ShaderCache"
                        | "GraphiteDawnCache"
                        | "DawnGraphiteCache"
                        | "DawnWebGPUCache"
                )
            {
                cache_jobs.push((entry.path(), format!("{browser_name} - {name}")));
            } else if is_dir && Self::is_chromium_profile_name(name) {
                profiles.push(entry.path());
            } else if name == "Cache" || name == "Network" || name == "History" {
                has_flat_markers = true;
            }
        }

        if profiles.is_empty() && has_flat_markers {
            profiles.push(profile_root.to_path_buf());
        }

        for profile in profiles {
            let profile_name = profile
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Default");
            let desc_prefix = format!("{browser_name} ({profile_name})");
            Self::collect_chromium_profile_cache_dirs(&profile, &desc_prefix, &mut cache_jobs);
        }

        match cache_jobs.len() {
            0 => {}
            1 => {
                let (dir, label) = &cache_jobs[0];
                clean_directory_contents_parallel(dir, true, true, &|_| true, mode, report, label);
            }
            n => {
                let next_idx = AtomicUsize::new(0);
                let worker_count = n.min(4);
                let skip_details = report.skip_details;
                let mod_name = report.module_name.clone();
                let locals = Mutex::new(Vec::with_capacity(worker_count));

                std::thread::scope(|s| {
                    for _ in 0..worker_count {
                        s.spawn(|| {
                            let mut local = if skip_details {
                                ModuleReport::summary_only(&mod_name)
                            } else {
                                ModuleReport::new(&mod_name)
                            };
                            loop {
                                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                                if idx >= cache_jobs.len() {
                                    break;
                                }
                                let (dir, label) = &cache_jobs[idx];
                                clean_directory_contents(
                                    dir,
                                    true,
                                    true,
                                    &|_| true,
                                    mode,
                                    &mut local,
                                    label,
                                );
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
            }
        }
    }

    pub fn clean_chromium_cookies(
        &self,
        profile_root: &Path,
        browser_name: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) {
        for profile in Self::chromium_profiles(profile_root) {
            let profile_name = profile
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Default");
            let desc_prefix = format!("{browser_name} ({profile_name})");
            let cookie_files = [
                profile.join("Network").join("Cookies"),
                profile.join("Network").join("Cookies-journal"),
                profile.join("Network").join("Trust Tokens"),
                profile.join("Network").join("Trust Tokens-journal"),
                profile.join("Cookies"),
                profile.join("Cookies-journal"),
            ];
            for f in cookie_files {
                if f.exists() {
                    Self::delete_browser_file(
                        f,
                        mode,
                        report,
                        &format!("{desc_prefix} - Cookies"),
                    );
                }
            }
        }
    }

    pub fn clean_chromium_history(
        &self,
        profile_root: &Path,
        browser_name: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) {
        for profile in Self::chromium_profiles(profile_root) {
            let profile_name = profile
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Default");
            let desc_prefix = format!("{browser_name} ({profile_name})");
            let history_files = [
                profile.join("History"),
                profile.join("History-journal"),
                profile.join("Visited Links"),
                profile.join("Top Sites"),
                profile.join("Top Sites-journal"),
                profile.join("Shortcuts"),
                profile.join("Shortcuts-journal"),
                profile.join("History Provider Cache"),
                profile.join("Network Action Predictor"),
                profile.join("Network Action Predictor-journal"),
            ];
            for f in history_files {
                if f.exists() {
                    Self::delete_browser_file(
                        f,
                        mode,
                        report,
                        &format!("{desc_prefix} - History"),
                    );
                }
            }
        }
    }

    fn opera_roots() -> Vec<(PathBuf, &'static str)> {
        let mut roots = Vec::new();
        for env_key in ["LOCALAPPDATA", "APPDATA"] {
            if let Some(base) = Self::get_env_path(env_key) {
                let op_base = base.join("Opera Software");
                let stable = op_base.join("Opera Stable");
                if stable.exists() {
                    roots.push((stable, "Opera Stable"));
                }
                let gx = op_base.join("Opera GX Stable");
                if gx.exists() {
                    roots.push((gx, "Opera GX"));
                }
            }
        }
        roots
    }

    pub fn clean_opera_caches(&self, mode: CleanMode, report: &mut ModuleReport) {
        for (root, label) in Self::opera_roots() {
            self.clean_chromium_caches(&root, label, mode, report);
        }
    }

    pub fn clean_opera_cookies(&self, mode: CleanMode, report: &mut ModuleReport) {
        for (root, label) in Self::opera_roots() {
            self.clean_chromium_cookies(&root, label, mode, report);
        }
    }

    pub fn clean_opera_history(&self, mode: CleanMode, report: &mut ModuleReport) {
        for (root, label) in Self::opera_roots() {
            self.clean_chromium_history(&root, label, mode, report);
        }
    }

    pub fn clean_firefox_caches(&self, mode: CleanMode, report: &mut ModuleReport) {
        let local_appdata = match Self::get_env_path("LOCALAPPDATA") {
            Some(p) => p,
            None => return,
        };
        let local_profiles = local_appdata
            .join("Mozilla")
            .join("Firefox")
            .join("Profiles");
        if let Ok(entries) = fs::read_dir(&local_profiles) {
            for entry in entries.flatten() {
                if is_plain_dir_entry(&entry) {
                    let profile_dir = entry.path();
                    let profile_name = profile_dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Profile");
                    let cache2 = profile_dir.join("cache2");
                    clean_directory_contents_parallel(
                        &cache2,
                        true,
                        true,
                        &|_| true,
                        mode,
                        report,
                        &format!("Firefox ({profile_name}) - Cache2"),
                    );

                    let startup_cache = profile_dir.join("startupCache");
                    clean_directory_contents(
                        &startup_cache,
                        true,
                        true,
                        &|_| true,
                        mode,
                        report,
                        &format!("Firefox ({profile_name}) - Startup Cache"),
                    );
                }
            }
        }
    }

    pub fn clean_firefox_cookies(&self, mode: CleanMode, report: &mut ModuleReport) {
        let roaming_appdata = match Self::get_env_path("APPDATA") {
            Some(p) => p,
            None => return,
        };
        let roaming_profiles = roaming_appdata
            .join("Mozilla")
            .join("Firefox")
            .join("Profiles");
        if roaming_profiles.exists()
            && let Ok(entries) = fs::read_dir(&roaming_profiles)
        {
            for entry in entries.flatten() {
                let profile_dir = entry.path();
                if profile_dir.is_dir() {
                    let profile_name = profile_dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Profile");
                    let desc_prefix = format!("Firefox ({profile_name})");

                    for f in ["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"] {
                        let target = profile_dir.join(f);
                        if target.exists() {
                            Self::delete_browser_file(
                                target,
                                mode,
                                report,
                                &format!("{desc_prefix} - Cookies DB"),
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn clean_firefox_history_and_sessions(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(roaming_appdata) = Self::get_env_path("APPDATA") else {
            return;
        };
        let profiles = roaming_appdata
            .join("Mozilla")
            .join("Firefox")
            .join("Profiles");
        let Ok(entries) = fs::read_dir(profiles) else {
            return;
        };

        for entry in entries.flatten() {
            let profile = entry.path();
            if !profile.is_dir() {
                continue;
            }
            let profile_name = profile
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Profile");
            for name in [
                "places.sqlite",
                "places.sqlite-wal",
                "places.sqlite-shm",
                "favicons.sqlite",
                "favicons.sqlite-wal",
                "favicons.sqlite-shm",
            ] {
                let target = profile.join(name);
                if target.exists() {
                    Self::delete_browser_file(
                        target,
                        mode,
                        report,
                        &format!("Firefox ({profile_name}) - History"),
                    );
                }
            }
            let sessions = profile.join("sessionstore-backups");
            clean_directory_contents(
                &sessions,
                true,
                true,
                &|_| true,
                mode,
                report,
                &format!("Firefox ({profile_name}) - Sessions"),
            );
        }
    }

    fn delete_browser_file(
        path: PathBuf,
        mode: CleanMode,
        report: &mut ModuleReport,
        description: &str,
    ) {
        match secure_delete_file(&path, mode) {
            CleanResult::Cleaned(size) => report.record_cleaned(path, size, description),
            CleanResult::DryRunFound(size) => report.record_scanned(path, size, description),
            CleanResult::ScheduledReboot(size) => {
                report.record_scheduled_reboot(path, size, description)
            }
            CleanResult::SkippedLocked(size) => {
                report.record_skipped_locked(path, size, format!("{description} (In Use)"))
            }
            CleanResult::SkippedPermission(size) => {
                report.record_skipped_permission(path, size, description)
            }
            CleanResult::Failed(size, error) => {
                report.record_failed(path, size, error, description)
            }
        }
    }

    pub fn clean_target(
        &self,
        target_id: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) -> bool {
        let local_appdata = match Self::get_env_path("LOCALAPPDATA") {
            Some(p) => p,
            None => return false,
        };
        let chrome_path = local_appdata
            .join("Google")
            .join("Chrome")
            .join("User Data");
        let edge_path = local_appdata
            .join("Microsoft")
            .join("Edge")
            .join("User Data");
        let brave_path = local_appdata
            .join("BraveSoftware")
            .join("Brave-Browser")
            .join("User Data");
        let vivaldi_path = local_appdata.join("Vivaldi").join("User Data");

        match target_id {
            "br_chrome_cache" => {
                if chrome_path.exists() {
                    self.clean_chromium_caches(&chrome_path, "Google Chrome", mode, report);
                }
                true
            }
            "br_chrome_cookies" => {
                if chrome_path.exists() {
                    self.clean_chromium_cookies(&chrome_path, "Google Chrome", mode, report);
                }
                true
            }
            "br_chrome_history" => {
                if chrome_path.exists() {
                    self.clean_chromium_history(&chrome_path, "Google Chrome", mode, report);
                }
                true
            }
            "br_edge_cache" => {
                if edge_path.exists() {
                    self.clean_chromium_caches(&edge_path, "Microsoft Edge", mode, report);
                }
                true
            }
            "br_edge_cookies" => {
                if edge_path.exists() {
                    self.clean_chromium_cookies(&edge_path, "Microsoft Edge", mode, report);
                }
                true
            }
            "br_edge_history" => {
                if edge_path.exists() {
                    self.clean_chromium_history(&edge_path, "Microsoft Edge", mode, report);
                }
                true
            }
            "br_firefox_cache" => {
                self.clean_firefox_caches(mode, report);
                true
            }
            "br_firefox_cookies" => {
                self.clean_firefox_cookies(mode, report);
                true
            }
            "br_firefox_history" => {
                self.clean_firefox_history_and_sessions(mode, report);
                true
            }
            "br_opera_cache" => {
                self.clean_opera_caches(mode, report);
                true
            }
            "br_opera_cookies" => {
                self.clean_opera_cookies(mode, report);
                true
            }
            "br_opera_history" => {
                self.clean_opera_history(mode, report);
                true
            }
            "br_brave_cache" => {
                if brave_path.exists() {
                    self.clean_chromium_caches(&brave_path, "Brave Browser", mode, report);
                }
                true
            }
            "br_brave_cookies" => {
                if brave_path.exists() {
                    self.clean_chromium_cookies(&brave_path, "Brave Browser", mode, report);
                }
                true
            }
            "br_brave_history" => {
                if brave_path.exists() {
                    self.clean_chromium_history(&brave_path, "Brave Browser", mode, report);
                }
                true
            }
            "br_vivaldi_cache" => {
                if vivaldi_path.exists() {
                    self.clean_chromium_caches(&vivaldi_path, "Vivaldi", mode, report);
                }
                true
            }
            "br_vivaldi_cookies" => {
                if vivaldi_path.exists() {
                    self.clean_chromium_cookies(&vivaldi_path, "Vivaldi", mode, report);
                }
                true
            }
            "br_vivaldi_history" => {
                if vivaldi_path.exists() {
                    self.clean_chromium_history(&vivaldi_path, "Vivaldi", mode, report);
                }
                true
            }
            _ => false,
        }
    }
}

impl CleanerModule for BrowserPrivacyEraser {
    fn id(&self) -> u32 {
        2
    }

    fn name(&self) -> &'static str {
        "Browser Privacy Eraser"
    }

    fn description(&self) -> &'static str {
        "Purges database cookies, disk caches, and session history for Chrome, Edge, Firefox, Opera, Brave, and Vivaldi"
    }

    fn targets_summary(&self) -> &'static str {
        "Chrome, Edge, Firefox, Opera/GX, Brave, Vivaldi (Cookies, Cache, Code Cache, Shaders, History, Sessions)"
    }

    fn safety_level(&self) -> &'static str {
        "HIGH // LOCK-SAFE PARALLEL PURGE"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let local_appdata = match Self::get_env_path("LOCALAPPDATA") {
            Some(p) => p,
            None => {
                report.duration_ms = start_time.elapsed().as_millis();
                return report;
            }
        };

        let chrome_path = local_appdata
            .join("Google")
            .join("Chrome")
            .join("User Data");
        let edge_path = local_appdata
            .join("Microsoft")
            .join("Edge")
            .join("User Data");
        let brave_path = local_appdata
            .join("BraveSoftware")
            .join("Brave-Browser")
            .join("User Data");
        let vivaldi_path = local_appdata.join("Vivaldi").join("User Data");

        let mod_name = self.name();
        let skip_details = report.skip_details;
        let done_count = AtomicUsize::new(0);
        let locals = Mutex::new(Vec::with_capacity(6));

        let run_chromium = |path: PathBuf, label: &'static str| {
            let mut local = if skip_details {
                ModuleReport::summary_only(mod_name)
            } else {
                ModuleReport::new(mod_name)
            };
            if path.is_dir() {
                self.clean_chromium_caches(&path, label, mode, &mut local);
                self.clean_chromium_cookies(&path, label, mode, &mut local);
                self.clean_chromium_history(&path, label, mode, &mut local);
            }
            let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
            render_progress(&format!("Auditing {label}"), done, 6);
            if let Ok(mut guard) = locals.lock() {
                guard.push(local);
            }
        };

        std::thread::scope(|s| {
            s.spawn(move || run_chromium(chrome_path, "Google Chrome"));
            s.spawn(move || run_chromium(edge_path, "Microsoft Edge"));
            s.spawn(|| {
                let mut local = if skip_details {
                    ModuleReport::summary_only(mod_name)
                } else {
                    ModuleReport::new(mod_name)
                };
                self.clean_firefox_caches(mode, &mut local);
                self.clean_firefox_cookies(mode, &mut local);
                self.clean_firefox_history_and_sessions(mode, &mut local);
                let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                render_progress("Auditing Mozilla Firefox", done, 6);
                if let Ok(mut guard) = locals.lock() {
                    guard.push(local);
                }
            });
            s.spawn(|| {
                let mut local = if skip_details {
                    ModuleReport::summary_only(mod_name)
                } else {
                    ModuleReport::new(mod_name)
                };
                self.clean_opera_caches(mode, &mut local);
                self.clean_opera_cookies(mode, &mut local);
                self.clean_opera_history(mode, &mut local);
                let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                render_progress("Auditing Opera & Opera GX", done, 6);
                if let Ok(mut guard) = locals.lock() {
                    guard.push(local);
                }
            });
            s.spawn(move || run_chromium(brave_path, "Brave Browser"));
            s.spawn(move || run_chromium(vivaldi_path, "Vivaldi"));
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
