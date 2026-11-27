use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::CleanerModule;
use crate::core::cleaner::{clean_directory_contents, clean_directory_contents_parallel};
use crate::core::ui::render_progress;
use crate::core::{CleanMode, ModuleReport};

pub struct DevToolsCleaner;

fn clean_batch_parallel(
    jobs: Vec<(PathBuf, &'static str)>,
    mode: CleanMode,
    report: &mut ModuleReport,
) {
    match jobs.len() {
        0 => {}
        1 => {
            clean_directory_contents_parallel(
                &jobs[0].0,
                true,
                true,
                &|_| true,
                mode,
                report,
                jobs[0].1,
            );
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
                            if idx >= jobs.len() {
                                break;
                            }
                            let (dir, label) = &jobs[idx];
                            clean_directory_contents_parallel(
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

impl DevToolsCleaner {
    pub fn new() -> Self {
        Self
    }

    fn get_env_path(var_name: &str) -> Option<PathBuf> {
        env::var_os(var_name).map(PathBuf::from)
    }

    /// 1. Node.js Package Caches (npm, pnpm, Yarn, Bun)
    pub fn clean_node_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut jobs = Vec::new();
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let npm_cache = local_appdata.join("npm-cache");
            if npm_cache.is_dir() {
                for sub in ["_cacache", "_logs", "_npx"] {
                    let dir = npm_cache.join(sub);
                    if dir.is_dir() {
                        jobs.push((dir, "npm Package & Log Cache"));
                    }
                }
            }

            let pnpm_cache = local_appdata.join("pnpm-cache");
            if pnpm_cache.is_dir() {
                jobs.push((pnpm_cache, "pnpm Metadata & Tarball Cache"));
            }

            let yarn_cache = local_appdata.join("Yarn").join("Cache");
            if yarn_cache.is_dir() {
                jobs.push((yarn_cache, "Yarn Package Cache"));
            }
        }

        if let Some(userprofile) = Self::get_env_path("USERPROFILE") {
            let bun_cache = userprofile.join(".bun").join("install").join("cache");
            if bun_cache.is_dir() {
                jobs.push((bun_cache, "Bun Package Install Cache"));
            }
        }

        clean_batch_parallel(jobs, mode, report);
    }

    /// 2. Python Package Caches (pip, uv, Poetry)
    pub fn clean_python_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let jobs: Vec<(PathBuf, &'static str)> = [
            (
                local_appdata.join("pip").join("Cache"),
                "Python pip HTTP & Wheel Cache",
            ),
            (
                local_appdata.join("uv").join("cache"),
                "Astral uv Package Cache",
            ),
            (
                local_appdata.join("pypoetry").join("Cache"),
                "Poetry Package Cache",
            ),
        ]
        .into_iter()
        .filter(|(dir, _)| dir.is_dir())
        .collect();

        clean_batch_parallel(jobs, mode, report);
    }

    /// 3. Java & Android Build Caches (Gradle Caches & Daemon Logs)
    pub fn clean_gradle_maven_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(userprofile) = Self::get_env_path("USERPROFILE") else {
            return;
        };
        let gradle_root = userprofile.join(".gradle");
        if !gradle_root.is_dir() {
            return;
        }

        let gradle_caches = gradle_root.join("caches");
        let gradle_daemon = gradle_root.join("daemon");
        clean_directory_contents_parallel(
            &gradle_caches,
            true,
            true,
            &|_| true,
            mode,
            report,
            "Gradle Build & Artifact Cache",
        );

        clean_directory_contents(
            &gradle_daemon,
            true,
            true,
            &|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("log"))
                    .unwrap_or(false)
            },
            mode,
            report,
            "Gradle Daemon Out Logs",
        );
    }

    /// 4. JetBrains IDE System Caches, JCEF WebView & Logs (preserves LocalHistory & plugins)
    pub fn clean_jetbrains_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let jb_root = local_appdata.join("JetBrains");
        let Ok(entries) = fs::read_dir(&jb_root) else {
            return;
        };

        let mut jobs = Vec::new();
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let Ok(sub_entries) = fs::read_dir(entry.path()) else {
                continue;
            };
            for sub in sub_entries.flatten() {
                let Ok(sub_meta) = sub.metadata() else {
                    continue;
                };
                if !sub_meta.is_dir() {
                    continue;
                }
                let fname = sub.file_name();
                let Some(name) = fname.to_str() else {
                    continue;
                };
                if matches!(
                    name,
                    "caches"
                        | "jcef_cache"
                        | "log"
                        | "tmp"
                        | "_temp_"
                        | "splash"
                        | "event-log-data"
                        | "junie-jcp-outbox"
                        | "llm-jcp-outbox"
                ) {
                    jobs.push((sub.path(), "JetBrains IDE System Cache & Logs"));
                }
            }
        }

        clean_batch_parallel(jobs, mode, report);
    }

    /// 5. .NET & NuGet HTTP v3 / Plugin Caches
    pub fn clean_nuget_dotnet_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") else {
            return;
        };
        let nuget_root = local_appdata.join("NuGet");
        let mut jobs = Vec::new();
        for sub in ["v3-cache", "plugins-cache", "Cache"] {
            let dir = nuget_root.join(sub);
            if dir.is_dir() {
                jobs.push((dir, "NuGet HTTP & Plugin Cache"));
            }
        }

        let nuget_scratch = local_appdata.join("Temp").join("NuGetScratch");
        if nuget_scratch.is_dir() {
            jobs.push((nuget_scratch, "NuGet Scratch Cache"));
        }

        clean_batch_parallel(jobs, mode, report);
    }

    /// 6. VS Code & Cursor IDE Caches, CachedData & Logs
    pub fn clean_vscode_cursor_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let Some(appdata) = Self::get_env_path("APPDATA") else {
            return;
        };
        let mut jobs = Vec::new();
        for (editor_folder, label) in [
            ("Code", "VS Code Cache & Logs"),
            ("Code - Insiders", "VS Code Insiders Cache & Logs"),
            ("Cursor", "Cursor AI IDE Cache & Logs"),
        ] {
            let editor_root = appdata.join(editor_folder);
            let Ok(entries) = fs::read_dir(&editor_root) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if !meta.is_dir() {
                    continue;
                }
                let fname = entry.file_name();
                let Some(name) = fname.to_str() else {
                    continue;
                };
                if matches!(
                    name,
                    "Cache"
                        | "CachedData"
                        | "Code Cache"
                        | "GPUCache"
                        | "DawnGraphiteCache"
                        | "DawnWebGPUCache"
                        | "logs"
                ) {
                    jobs.push((entry.path(), label));
                } else if name == "Crashpad" {
                    let reports = entry.path().join("reports");
                    if reports.is_dir() {
                        jobs.push((reports, label));
                    }
                }
            }
        }

        clean_batch_parallel(jobs, mode, report);
    }

    /// 7. Rust Cargo Registry Archive Cache (.crate tarballs)
    pub fn clean_cargo_rust_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        if let Some(userprofile) = Self::get_env_path("USERPROFILE") {
            let cargo_cache = userprofile.join(".cargo").join("registry").join("cache");
            clean_directory_contents_parallel(
                &cargo_cache,
                true,
                true,
                &|_| true,
                mode,
                report,
                "Rust Cargo Registry Crate Cache",
            );
        }
    }

    /// 8. AI & Headless Browser Caches (HuggingFace Hub, Playwright, Puppeteer)
    pub fn clean_ai_models_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut jobs = Vec::new();
        if let Some(userprofile) = Self::get_env_path("USERPROFILE") {
            let hf_cache = userprofile.join(".cache").join("huggingface");
            if hf_cache.is_dir() {
                jobs.push((hf_cache, "HuggingFace Hub Cache"));
            }

            let puppeteer_cache = userprofile.join(".cache").join("puppeteer");
            if puppeteer_cache.is_dir() {
                jobs.push((puppeteer_cache, "Puppeteer Browser Cache"));
            }
        }

        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let playwright_cache = local_appdata.join("ms-playwright");
            if playwright_cache.is_dir() {
                jobs.push((playwright_cache, "Playwright Headless Browser Cache"));
            }
        }

        clean_batch_parallel(jobs, mode, report);
    }

    pub fn clean_target(
        &self,
        target_id: &str,
        mode: CleanMode,
        report: &mut ModuleReport,
    ) -> bool {
        match target_id {
            "dev_node_cache" => {
                self.clean_node_cache(mode, report);
                true
            }
            "dev_python_cache" => {
                self.clean_python_cache(mode, report);
                true
            }
            "dev_gradle_maven_cache" => {
                self.clean_gradle_maven_cache(mode, report);
                true
            }
            "dev_jetbrains_cache" => {
                self.clean_jetbrains_cache(mode, report);
                true
            }
            "dev_nuget_dotnet_cache" => {
                self.clean_nuget_dotnet_cache(mode, report);
                true
            }
            "dev_vscode_cursor_cache" => {
                self.clean_vscode_cursor_cache(mode, report);
                true
            }
            "dev_cargo_rust_cache" => {
                self.clean_cargo_rust_cache(mode, report);
                true
            }
            "dev_ai_models_cache" => {
                self.clean_ai_models_cache(mode, report);
                true
            }
            _ => false,
        }
    }
}

impl CleanerModule for DevToolsCleaner {
    fn id(&self) -> u32 {
        6
    }

    fn name(&self) -> &'static str {
        "Developer & AI Toolchain Purifier"
    }

    fn description(&self) -> &'static str {
        "Purges package manager caches (npm/pnpm/pip/uv/Gradle/NuGet/Cargo), IDE caches (JetBrains/VS Code/Cursor), and AI/browser caches"
    }

    fn targets_summary(&self) -> &'static str {
        "npm/pnpm/Yarn, pip/uv, Gradle, JetBrains IDEs, NuGet, VS Code & Cursor, Cargo Registry, HuggingFace & Playwright"
    }

    fn safety_level(&self) -> &'static str {
        "SAFE // REBUILDABLE PACKAGE MANAGER & IDE CACHES"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let targets = [
            (
                "dev_node_cache",
                "Node.js Package Caches (npm, pnpm, Yarn, Bun)",
            ),
            (
                "dev_python_cache",
                "Python Package Caches (pip, uv, Poetry)",
            ),
            (
                "dev_gradle_maven_cache",
                "Java & Android Build Caches (Gradle)",
            ),
            ("dev_jetbrains_cache", "JetBrains IDE System Caches & Logs"),
            (
                "dev_nuget_dotnet_cache",
                ".NET & NuGet HTTP / Plugin Caches",
            ),
            (
                "dev_vscode_cursor_cache",
                "VS Code & Cursor AI IDE Caches & Logs",
            ),
            ("dev_cargo_rust_cache", "Rust Cargo Registry Crate Cache"),
            (
                "dev_ai_models_cache",
                "AI & Headless Browser Caches (HuggingFace, Playwright)",
            ),
        ];
        let total = targets.len();
        let next_idx = AtomicUsize::new(0);
        let done_count = AtomicUsize::new(0);
        let skip_details = report.skip_details;
        let mod_name = self.name();
        let locals = Mutex::new(Vec::with_capacity(total));

        std::thread::scope(|s| {
            for _ in 0..total.min(6) {
                s.spawn(|| {
                    let mut local = if skip_details {
                        ModuleReport::summary_only(mod_name)
                    } else {
                        ModuleReport::new(mod_name)
                    };
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= total {
                            break;
                        }
                        let (tid, label) = targets[idx];
                        self.clean_target(tid, mode, &mut local);
                        let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                        render_progress(label, done, total);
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
