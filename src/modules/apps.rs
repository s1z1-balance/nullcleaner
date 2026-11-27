use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::CleanerModule;
use crate::core::cleaner::{clean_directory_contents, clean_directory_contents_parallel};
use crate::core::ui::render_progress;
use crate::core::{CleanMode, ModuleReport};

pub struct AppCacheCleaner;

type AppTask = Box<dyn FnOnce(&mut ModuleReport) + Send>;

fn is_plain_dir(entry: &fs::DirEntry) -> bool {
    let Ok(metadata) = entry.metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    #[cfg(not(windows))]
    if metadata.file_type().is_symlink() {
        return false;
    }
    metadata.file_type().is_dir()
}

fn new_matching_report(template: &ModuleReport) -> ModuleReport {
    if template.skip_details {
        ModuleReport::summary_only(&template.module_name)
    } else {
        ModuleReport::new(&template.module_name)
    }
}

fn run_scoped_tasks<F>(report: &mut ModuleReport, tasks: Vec<F>)
where
    F: FnOnce(&mut ModuleReport) + Send,
{
    match tasks.len() {
        0 => {}
        1 => {
            if let Some(task) = tasks.into_iter().next() {
                task(report);
            }
        }
        n => {
            let worker_count = n.min(4);
            let slots: Vec<Mutex<Option<F>>> = tasks.into_iter().map(|t| Mutex::new(Some(t))).collect();
            let next_idx = AtomicUsize::new(0);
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
                            if idx >= slots.len() {
                                break;
                            }
                            let task = slots[idx].lock().ok().and_then(|mut g| g.take());
                            if let Some(f) = task {
                                f(&mut local);
                            }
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

impl AppCacheCleaner {
    pub fn new() -> Self {
        Self
    }

    fn get_env_path(var_name: &str) -> Option<PathBuf> {
        env::var_os(var_name).map(PathBuf::from)
    }

    fn collect_chromium_profile_dirs(profile_root: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(profile_root) else {
            return;
        };
        for entry in entries.flatten() {
            if !is_plain_dir(&entry) {
                continue;
            }
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if name.eq_ignore_ascii_case("Cache")
                || name.eq_ignore_ascii_case("Code Cache")
                || name.eq_ignore_ascii_case("GPUCache")
                || name.eq_ignore_ascii_case("DawnGraphiteCache")
                || name.eq_ignore_ascii_case("DawnWebGPUCache")
            {
                out.push(entry.path());
            } else if name.eq_ignore_ascii_case("Service Worker") {
                let sw = entry.path();
                out.push(sw.join("CacheStorage"));
                out.push(sw.join("ScriptCache"));
            }
        }
    }

    /// Helper to clean standard Chromium/Electron/EBWebView cache directories inside a profile or root.
    /// Enumerates `root` once instead of probing every expected subdirectory individually.
    fn clean_chromium_cache_tree(
        root: &Path,
        mode: CleanMode,
        report: &mut ModuleReport,
        label: &str,
    ) {
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };

        let mut target_dirs = Vec::new();
        for entry in entries.flatten() {
            if !is_plain_dir(&entry) {
                continue;
            }
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };

            if name.eq_ignore_ascii_case("Cache")
                || name.eq_ignore_ascii_case("Code Cache")
                || name.eq_ignore_ascii_case("GPUCache")
                || name.eq_ignore_ascii_case("DawnGraphiteCache")
                || name.eq_ignore_ascii_case("DawnWebGPUCache")
                || name.eq_ignore_ascii_case("GrShaderCache")
                || name.eq_ignore_ascii_case("ShaderCache")
                || name.eq_ignore_ascii_case("GraphiteDawnCache")
                || name.eq_ignore_ascii_case("BrowserMetrics")
            {
                target_dirs.push(entry.path());
            } else if name.eq_ignore_ascii_case("Crashpad") {
                target_dirs.push(entry.path().join("reports"));
            } else if name.eq_ignore_ascii_case("Service Worker") {
                let sw = entry.path();
                target_dirs.push(sw.join("CacheStorage"));
                target_dirs.push(sw.join("ScriptCache"));
            } else if name.eq_ignore_ascii_case("Default")
                || name.starts_with("WV2Profile_")
                || name.starts_with("Profile ")
            {
                Self::collect_chromium_profile_dirs(&entry.path(), &mut target_dirs);
            }
        }

        match target_dirs.len() {
            0 => {}
            1 => {
                clean_directory_contents_parallel(
                    &target_dirs[0],
                    true,
                    true,
                    &|_| true,
                    mode,
                    report,
                    label,
                );
            }
            _ => {
                let next_idx = AtomicUsize::new(0);
                let worker_count = target_dirs.len().min(4);
                let template = new_matching_report(report);
                let locals = Mutex::new(Vec::with_capacity(worker_count));

                std::thread::scope(|s| {
                    for _ in 0..worker_count {
                        s.spawn(|| {
                            let mut local = new_matching_report(&template);
                            loop {
                                let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                                if idx >= target_dirs.len() {
                                    break;
                                }
                                clean_directory_contents(
                                    &target_dirs[idx],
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

    /// 1. Steam Client HTML Cache, HTTP Cache, Logs & Crash Dumps
    pub fn clean_steam_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let local_htmlcache =
            Self::get_env_path("LOCALAPPDATA").map(|p| p.join("Steam").join("htmlcache"));

        let prog_x86 = Self::get_env_path("ProgramFiles(x86)")
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
        let steam_root = prog_x86.join("Steam");
        let steam_exists = steam_root.is_dir();

        let mut tasks: Vec<AppTask> = Vec::new();
        if let Some(steam_htmlcache) = local_htmlcache {
            tasks.push(Box::new(move |r| {
                Self::clean_chromium_cache_tree(
                    &steam_htmlcache,
                    mode,
                    r,
                    "Steam Client HTML & GPU Cache",
                );
            }));
        }

        if steam_exists {
            let http_cache = steam_root.join("appcache").join("httpcache");
            tasks.push(Box::new(move |r| {
                clean_directory_contents_parallel(
                    &http_cache,
                    true,
                    true,
                    &|_| true,
                    mode,
                    r,
                    "Steam AppCache HTTP Cache",
                );
            }));

            let steam_logs = steam_root.join("logs");
            tasks.push(Box::new(move |r| {
                clean_directory_contents(
                    &steam_logs,
                    true,
                    true,
                    &|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|ext| {
                                ext.eq_ignore_ascii_case("txt")
                                    || ext.eq_ignore_ascii_case("log")
                                    || ext.eq_ignore_ascii_case("old")
                            })
                            .unwrap_or(false)
                    },
                    mode,
                    r,
                    "Steam Diagnostic Logs",
                );
            }));

            let steam_dumps = steam_root.join("dumps");
            tasks.push(Box::new(move |r| {
                clean_directory_contents(
                    &steam_dumps,
                    true,
                    true,
                    &|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|ext| ext.eq_ignore_ascii_case("dmp"))
                            .unwrap_or(false)
                    },
                    mode,
                    r,
                    "Steam Crash Dumps",
                );
            }));
        }

        run_scoped_tasks(report, tasks);
    }

    /// 2. Epic Games Launcher Webcache, Logs & Crash Reports
    pub fn clean_epic_games_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let epic_saved = local_appdata.join("EpicGamesLauncher").join("Saved");
        let Ok(entries) = fs::read_dir(&epic_saved) else {
            return;
        };

        let mut tasks: Vec<AppTask> = Vec::new();
        for entry in entries.flatten() {
            if !is_plain_dir(&entry) {
                continue;
            }
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let path = entry.path();

            if name.len() >= 8 && name[..8].eq_ignore_ascii_case("webcache") {
                tasks.push(Box::new(move |r| {
                    Self::clean_chromium_cache_tree(&path, mode, r, "Epic Games Launcher Webcache");
                }));
            } else if name.eq_ignore_ascii_case("Logs") {
                tasks.push(Box::new(move |r| {
                    clean_directory_contents(
                        &path,
                        true,
                        true,
                        &|p| {
                            p.extension()
                                .and_then(|e| e.to_str())
                                .map(|ext| {
                                    ext.eq_ignore_ascii_case("log")
                                        || ext.eq_ignore_ascii_case("txt")
                                        || ext.eq_ignore_ascii_case("bak")
                                })
                                .unwrap_or(false)
                        },
                        mode,
                        r,
                        "Epic Games Launcher Logs",
                    );
                }));
            } else if name.eq_ignore_ascii_case("Crashes") {
                tasks.push(Box::new(move |r| {
                    clean_directory_contents(
                        &path,
                        true,
                        true,
                        &|_| true,
                        mode,
                        r,
                        "Epic Games Crash Reports",
                    );
                }));
            }
        }

        run_scoped_tasks(report, tasks);
    }

    /// 3. Zoom Logs & WebView2 Cache
    pub fn clean_zoom_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(appdata) = Self::get_env_path("APPDATA") else {
            return;
        };
        let zoom_root = appdata.join("Zoom");
        if !zoom_root.is_dir() {
            return;
        }

        let mut tasks: Vec<AppTask> = Vec::new();
        let zoom_logs = zoom_root.join("logs");
        tasks.push(Box::new(move |r| {
            clean_directory_contents(
                &zoom_logs,
                true,
                true,
                &|_| true,
                mode,
                r,
                "Zoom Diagnostic Logs & Crash Dumps",
            );
        }));

        let webview_x64 = zoom_root.join("data").join("WebviewCacheX64");
        if let Ok(entries) = fs::read_dir(&webview_x64) {
            for entry in entries.flatten() {
                if is_plain_dir(&entry) {
                    let ebwebview = entry.path().join("EBWebView");
                    tasks.push(Box::new(move |r| {
                        Self::clean_chromium_cache_tree(
                            &ebwebview,
                            mode,
                            r,
                            "Zoom WebView2 Cache",
                        );
                    }));
                }
            }
        }

        run_scoped_tasks(report, tasks);
    }

    /// 4. Microsoft OneDrive & Office Telemetry / WebService Cache
    pub fn clean_onedrive_office_logs(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let ms_root = local_appdata.join("Microsoft");
        if !ms_root.is_dir() {
            return;
        }

        let mut tasks: Vec<AppTask> = Vec::new();
        for onedrive_sub in ["OneDrive\\logs", "OneDrive\\setup\\logs"] {
            let dir = ms_root.join(onedrive_sub);
            tasks.push(Box::new(move |r| {
                clean_directory_contents(
                    &dir,
                    true,
                    true,
                    &|_| true,
                    mode,
                    r,
                    "Microsoft OneDrive Diagnostic Logs",
                );
            }));
        }

        for office_sub in [
            "Office\\16.0\\Wef",
            "Office\\16.0\\WebServiceCache\\AllUsers",
        ] {
            let dir = ms_root.join(office_sub);
            tasks.push(Box::new(move |r| {
                clean_directory_contents(
                    &dir,
                    true,
                    true,
                    &|_| true,
                    mode,
                    r,
                    "Microsoft Office Web Extension & Service Cache",
                );
            }));
        }

        run_scoped_tasks(report, tasks);
    }

    /// 5. Discord Desktop Client Cache
    pub fn clean_discord_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(appdata) = Self::get_env_path("APPDATA") else {
            return;
        };
        let mut tasks: Vec<AppTask> = Vec::new();
        for variant in ["discord", "discordptb", "discordcanary"] {
            let discord_dir = appdata.join(variant);
            if discord_dir.is_dir() {
                tasks.push(Box::new(move |r| {
                    Self::clean_chromium_cache_tree(&discord_dir, mode, r, "Discord Client Cache");
                }));
            }
        }
        run_scoped_tasks(report, tasks);
    }

    /// 6. Microsoft Teams (New & Classic) and Slack Cache
    pub fn clean_teams_slack_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut tasks: Vec<AppTask> = Vec::new();

        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let new_teams_eb = local_appdata
                .join("Packages")
                .join("MSTeams_8wekyb3d8bbwe")
                .join("LocalCache")
                .join("Microsoft")
                .join("MSTeams")
                .join("EBWebView");
            if new_teams_eb.is_dir() {
                tasks.push(Box::new(move |r| {
                    Self::clean_chromium_cache_tree(
                        &new_teams_eb,
                        mode,
                        r,
                        "Microsoft Teams (New) WebView Cache",
                    );
                }));
            }
        }

        if let Some(appdata) = Self::get_env_path("APPDATA") {
            let classic_teams = appdata.join("Microsoft").join("Teams");
            if classic_teams.is_dir() {
                tasks.push(Box::new(move |r| {
                    Self::clean_chromium_cache_tree(
                        &classic_teams,
                        mode,
                        r,
                        "Microsoft Teams (Classic) Cache",
                    );
                }));
            }

            let slack_dir = appdata.join("Slack");
            if slack_dir.is_dir() {
                let slack_logs = slack_dir.join("logs");
                tasks.push(Box::new(move |r| {
                    Self::clean_chromium_cache_tree(&slack_dir, mode, r, "Slack Client Cache");
                    clean_directory_contents(
                        &slack_logs,
                        true,
                        true,
                        &|_| true,
                        mode,
                        r,
                        "Slack Client Logs",
                    );
                }));
            }
        }

        run_scoped_tasks(report, tasks);
    }

    /// 7. Spotify Audio Data & Embedded Browser Cache
    pub fn clean_spotify_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };

        let mut tasks: Vec<AppTask> = Vec::new();

        let spotify_root = local_appdata.join("Spotify");
        if spotify_root.is_dir() {
            let data_dir = spotify_root.join("Data");
            tasks.push(Box::new(move |r| {
                clean_directory_contents_parallel(
                    &data_dir,
                    true,
                    true,
                    &|_| true,
                    mode,
                    r,
                    "Spotify Audio Stream Cache",
                );
            }));
            let browser_dir = spotify_root.join("Browser");
            tasks.push(Box::new(move |r| {
                Self::clean_chromium_cache_tree(
                    &browser_dir,
                    mode,
                    r,
                    "Spotify Embedded Browser Cache",
                );
            }));
        }

        let store_spotify = local_appdata
            .join("Packages")
            .join("SpotifyAB.SpotifyMusic_zpdnekdrzrea0")
            .join("LocalCache")
            .join("Spotify");
        if store_spotify.is_dir() {
            let data_dir = store_spotify.join("Data");
            tasks.push(Box::new(move |r| {
                clean_directory_contents_parallel(
                    &data_dir,
                    true,
                    true,
                    &|_| true,
                    mode,
                    r,
                    "Spotify (Store) Audio Stream Cache",
                );
            }));
            let browser_dir = store_spotify.join("Browser");
            tasks.push(Box::new(move |r| {
                Self::clean_chromium_cache_tree(
                    &browser_dir,
                    mode,
                    r,
                    "Spotify (Store) Browser Cache",
                );
            }));
        }

        run_scoped_tasks(report, tasks);
    }

    /// 8. Windows Widgets (WebExperience) & Microsoft Store Cache
    pub fn clean_windows_widgets_store(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let pkgs = local_appdata.join("Packages");
        if !pkgs.is_dir() {
            return;
        }

        let mut tasks: Vec<AppTask> = Vec::new();

        let widgets_eb = pkgs
            .join("MicrosoftWindows.Client.WebExperience_cw5n1h2txyewy")
            .join("LocalState")
            .join("EBWebView");
        if widgets_eb.is_dir() {
            tasks.push(Box::new(move |r| {
                Self::clean_chromium_cache_tree(
                    &widgets_eb,
                    mode,
                    r,
                    "Windows Widgets WebExperience Cache",
                );
            }));
        }

        let store_pkg = pkgs.join("Microsoft.WindowsStore_8wekyb3d8bbwe");
        if store_pkg.is_dir() {
            for sub in ["LocalCache", "TempState"] {
                let dir = store_pkg.join(sub);
                tasks.push(Box::new(move |r| {
                    clean_directory_contents_parallel(
                        &dir,
                        true,
                        true,
                        &|_| true,
                        mode,
                        r,
                        "Microsoft Store Cache",
                    );
                }));
            }
        }

        run_scoped_tasks(report, tasks);
    }

    pub fn clean_target(
        &self,
        target_id: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) -> bool {
        match target_id {
            "app_steam_cache" => {
                self.clean_steam_cache(mode, report);
                true
            }
            "app_epic_games_cache" => {
                self.clean_epic_games_cache(mode, report);
                true
            }
            "app_zoom_cache" => {
                self.clean_zoom_cache(mode, report);
                true
            }
            "app_onedrive_office_logs" => {
                self.clean_onedrive_office_logs(mode, report);
                true
            }
            "app_discord_cache" => {
                self.clean_discord_cache(mode, report);
                true
            }
            "app_teams_slack_cache" => {
                self.clean_teams_slack_cache(mode, report);
                true
            }
            "app_spotify_cache" => {
                self.clean_spotify_cache(mode, report);
                true
            }
            "app_windows_widgets_store" | "rule_windows_widgets_cache" => {
                self.clean_windows_widgets_store(mode, report);
                true
            }
            _ => false,
        }
    }
}

impl CleanerModule for AppCacheCleaner {
    fn id(&self) -> u32 {
        5
    }

    fn name(&self) -> &'static str {
        "Desktop Application Cache Purifier"
    }

    fn description(&self) -> &'static str {
        "Purges caches and logs for Steam, Epic Games, Zoom, OneDrive/Office, Discord, Teams/Slack, Spotify, and Windows Widgets/Store"
    }

    fn targets_summary(&self) -> &'static str {
        "Steam, Epic Games, Zoom, OneDrive & Office, Discord, Teams & Slack, Spotify, Windows Widgets & Store"
    }

    fn safety_level(&self) -> &'static str {
        "SAFE // VERIFIED APPLICATION CACHES & LOGS (PRESERVES LOGINS)"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let targets = [
            ("app_steam_cache", "Steam Client HTML, HTTP Cache & Logs"),
            ("app_epic_games_cache", "Epic Games Launcher Webcache & Logs"),
            ("app_zoom_cache", "Zoom Diagnostic Logs & WebView2 Cache"),
            (
                "app_onedrive_office_logs",
                "OneDrive & Office Telemetry / WebService Cache",
            ),
            ("app_discord_cache", "Discord Desktop Client Cache"),
            ("app_teams_slack_cache", "Microsoft Teams & Slack Client Cache"),
            ("app_spotify_cache", "Spotify Audio Stream & Browser Cache"),
            (
                "app_windows_widgets_store",
                "Windows Widgets & Microsoft Store Cache",
            ),
        ];
        let total = targets.len();
        let next_idx = AtomicUsize::new(0);
        let done_count = AtomicUsize::new(0);
        let locals = Mutex::new(Vec::with_capacity(total));
        let mod_name = self.name();

        std::thread::scope(|s| {
            for _ in 0..total.min(8) {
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
