use std::env;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::CleanerModule;
use crate::core::cleaner::{clean_directory_contents, clean_directory_contents_parallel};
use crate::core::ui::render_progress;
use crate::core::{CleanMode, ModuleReport};

pub struct GraphicsCleaner;

fn clean_shader_dirs_parallel(
    dirs: Vec<(PathBuf, &'static str)>,
    mode: CleanMode,
    report: &mut ModuleReport,
) {
    match dirs.len() {
        0 => {}
        1 => {
            clean_directory_contents_parallel(
                &dirs[0].0,
                true,
                true,
                &|_| true,
                mode,
                report,
                dirs[0].1,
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
                            if idx >= dirs.len() {
                                break;
                            }
                            let (dir, label) = &dirs[idx];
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

impl GraphicsCleaner {
    pub fn new() -> Self {
        Self
    }

    fn get_env_path(var_name: &str) -> Option<PathBuf> {
        env::var_os(var_name).map(PathBuf::from)
    }

    /// 1. Explorer Thumbnail & Icon Databases
    pub fn clean_thumbnails(&self, mode: CleanMode, report: &mut ModuleReport) {
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let explorer_dir = local_appdata
                .join("Microsoft")
                .join("Windows")
                .join("Explorer");

            if explorer_dir.exists() {
                clean_directory_contents(
                    &explorer_dir,
                    false,
                    true,
                    &|p| {
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                            let lower = name.to_ascii_lowercase();
                            (lower.starts_with("thumbcache_") || lower.starts_with("iconcache_"))
                                && lower.ends_with(".db")
                        } else {
                            false
                        }
                    },
                    mode,
                    report,
                    "Explorer Thumbnail & Icon Cache",
                );

                let thumb_to_delete = explorer_dir.join("ThumbCacheToDelete");
                if thumb_to_delete.exists() {
                    clean_directory_contents(
                        &thumb_to_delete,
                        true,
                        true,
                        &|_| true,
                        mode,
                        report,
                        "Explorer ThumbCacheToDelete",
                    );
                }
            }
        }
    }

    /// 2. DirectX 11/12 Compiled Shader Cache
    pub fn clean_directx_shaders(&self, mode: CleanMode, report: &mut ModuleReport) {
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let d3d_cache = local_appdata.join("D3DSCache");
            clean_directory_contents_parallel(
                &d3d_cache,
                true,
                true,
                &|_| true,
                mode,
                report,
                "DirectX Shader Cache",
            );
        }
    }

    /// 3. NVIDIA & AMD GPU Driver Shader Caches
    pub fn clean_gpu_shaders(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut dirs = Vec::new();
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            for (dir, label) in [
                (
                    local_appdata.join("NVIDIA").join("DXCache"),
                    "NVIDIA DXCache",
                ),
                (
                    local_appdata.join("NVIDIA").join("GLCache"),
                    "NVIDIA GLCache",
                ),
                (
                    local_appdata.join("NVIDIA Corporation").join("NV_Cache"),
                    "NVIDIA NV_Cache",
                ),
                (local_appdata.join("AMD").join("DxCache"), "AMD DxCache"),
                (local_appdata.join("AMD").join("GLCache"), "AMD GLCache"),
                (local_appdata.join("AMD").join("VkCache"), "AMD VkCache"),
            ] {
                if dir.is_dir() {
                    dirs.push((dir, label));
                }
            }
        }

        if let Some(userprofile) = Self::get_env_path("USERPROFILE") {
            let nv_low = userprofile
                .join("AppData")
                .join("LocalLow")
                .join("NVIDIA")
                .join("PerDriverVersion");
            for sub in ["DXCache", "GLCache"] {
                let dir = nv_low.join(sub);
                if dir.is_dir() {
                    dirs.push((dir, "NVIDIA PerDriver Shader Cache"));
                }
            }
        }

        clean_shader_dirs_parallel(dirs, mode, report);
    }

    /// 4. Intel GPU Shader Cache & Vulkan Pipeline Cache
    pub fn clean_intel_vulkan_shaders(&self, mode: CleanMode, report: &mut ModuleReport) {
        let mut dirs = Vec::new();
        if let Some(userprofile) = Self::get_env_path("USERPROFILE") {
            let d = userprofile
                .join("AppData")
                .join("LocalLow")
                .join("Intel")
                .join("ShaderCache");
            if d.is_dir() {
                dirs.push((d, "Intel LocalLow ShaderCache"));
            }
        }
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let d1 = local_appdata.join("Intel").join("ShaderCache");
            if d1.is_dir() {
                dirs.push((d1, "Intel Local ShaderCache"));
            }
            let d2 = local_appdata.join("VulkanCache");
            if d2.is_dir() {
                dirs.push((d2, "Vulkan Pipeline Cache"));
            }
        }
        if let Some(appdata) = Self::get_env_path("APPDATA") {
            let d = appdata.join("Intel").join("ShaderCache");
            if d.is_dir() {
                dirs.push((d, "Intel Roaming ShaderCache"));
            }
        }
        if let Some(progdata) = Self::get_env_path("PROGRAMDATA") {
            let d = progdata.join("Intel").join("ShaderCache");
            if d.is_dir() {
                dirs.push((d, "Intel ProgramData ShaderCache"));
            }
        }

        clean_shader_dirs_parallel(dirs, mode, report);
    }

    /// 5. Windows Photos & Media Engine Cache
    pub fn clean_windows_photos_cache(&self, mode: CleanMode, report: &mut ModuleReport) {
        if let Some(local_appdata) = Self::get_env_path("LOCALAPPDATA") {
            let photos_pkg = local_appdata
                .join("Packages")
                .join("Microsoft.Windows.Photos_8wekyb3d8bbwe");
            if !photos_pkg.exists() {
                return;
            }

            let temp_state = photos_pkg.join("TempState");
            if temp_state.exists() {
                clean_directory_contents(
                    &temp_state,
                    true,
                    true,
                    &|_| true,
                    mode,
                    report,
                    "Windows Photos TempState",
                );
            }

            let local_state = photos_pkg.join("LocalState");
            if local_state.exists() {
                clean_directory_contents(
                    &local_state,
                    false,
                    true,
                    &|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|name| {
                                let lower = name.to_ascii_lowercase();
                                lower.ends_with(".db")
                                    || lower.ends_with(".db-wal")
                                    || lower.ends_with(".db-shm")
                                    || lower.ends_with(".sqlite-wal")
                                    || lower.ends_with(".sqlite-shm")
                                    || lower.ends_with(".etl")
                                    || lower.ends_with(".bak")
                                    || lower.ends_with(".log")
                                    || lower.ends_with(".old")
                            })
                            .unwrap_or(false)
                    },
                    mode,
                    report,
                    "Windows Photos LocalState DB & Logs",
                );

                for tile_sub in [
                    "PhotosAppTile",
                    "PhotosAppBackground",
                    "PhotosAppLockscreen",
                ] {
                    let tile_dir = local_state.join(tile_sub);
                    if tile_dir.exists() {
                        clean_directory_contents(
                            &tile_dir,
                            true,
                            true,
                            &|p| {
                                p.extension()
                                    .and_then(|e| e.to_str())
                                    .map(|ext| {
                                        ext.eq_ignore_ascii_case("jpg")
                                            || ext.eq_ignore_ascii_case("png")
                                    })
                                    .unwrap_or(false)
                            },
                            mode,
                            report,
                            "Windows Photos Tile Cache",
                        );
                    }
                }

                let ebwebview = local_state.join("EBWebView");
                if ebwebview.exists() {
                    for root_shader in [
                        "GrShaderCache",
                        "ShaderCache",
                        "GraphiteDawnCache",
                        "DawnGraphiteCache",
                        "DawnWebGPUCache",
                    ] {
                        let dir = ebwebview.join(root_shader);
                        if dir.exists() {
                            clean_directory_contents(
                                &dir,
                                true,
                                true,
                                &|_| true,
                                mode,
                                report,
                                "Windows Photos WebView Shader Cache",
                            );
                        }
                    }

                    let default_prof = ebwebview.join("Default");
                    if default_prof.exists() {
                        for c_dir in [
                            "Cache",
                            "Code Cache",
                            "GPUCache",
                            "DawnGraphiteCache",
                            "DawnWebGPUCache",
                            "Service Worker\\CacheStorage",
                            "Service Worker\\ScriptCache",
                        ] {
                            let target = default_prof.join(c_dir);
                            if target.exists() {
                                clean_directory_contents(
                                    &target,
                                    true,
                                    true,
                                    &|_| true,
                                    mode,
                                    report,
                                    "Windows Photos Media & WebView Cache",
                                );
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
            "gfx_thumbnails" | "fs_thumbnails" => {
                self.clean_thumbnails(mode, report);
                true
            }
            "gfx_directx_shaders" | "fs_directx_shaders" => {
                self.clean_directx_shaders(mode, report);
                true
            }
            "gfx_gpu_shaders" | "fs_gpu_shaders" => {
                self.clean_gpu_shaders(mode, report);
                true
            }
            "gfx_intel_vulkan_shaders" => {
                self.clean_intel_vulkan_shaders(mode, report);
                true
            }
            "gfx_windows_photos_cache" => {
                self.clean_windows_photos_cache(mode, report);
                true
            }
            _ => false,
        }
    }
}

impl CleanerModule for GraphicsCleaner {
    fn id(&self) -> u32 {
        4
    }

    fn name(&self) -> &'static str {
        "Graphics, Shader & Media Purifier"
    }

    fn description(&self) -> &'static str {
        "Purges DirectX, NVIDIA, AMD, Intel & Vulkan shader caches, Explorer thumbnails, and Windows Photos media caches"
    }

    fn targets_summary(&self) -> &'static str {
        "Explorer Thumbnails, D3DSCache, NVIDIA/AMD/Intel/Vulkan Shaders, Windows Photos Media Cache"
    }

    fn safety_level(&self) -> &'static str {
        "SAFE // REBUILDABLE GPU SHADER & THUMBNAIL CACHES"
    }

    fn execute(&self, mode: CleanMode) -> ModuleReport {
        let mut report = ModuleReport::new(self.name());
        let start_time = Instant::now();

        let targets = [
            ("gfx_thumbnails", "Explorer Thumbnail & Icon Caches"),
            ("gfx_directx_shaders", "DirectX Compiled Shader Cache"),
            ("gfx_gpu_shaders", "NVIDIA & AMD GPU Driver Shaders"),
            (
                "gfx_intel_vulkan_shaders",
                "Intel ShaderCache & Vulkan Pipeline Cache",
            ),
            (
                "gfx_windows_photos_cache",
                "Windows Photos & Media Engine Cache",
            ),
        ];
        let total = targets.len();
        let next_idx = AtomicUsize::new(0);
        let done_count = AtomicUsize::new(0);
        let skip_details = report.skip_details;
        let mod_name = self.name();
        let locals = Mutex::new(Vec::with_capacity(total));

        std::thread::scope(|s| {
            for _ in 0..total {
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
