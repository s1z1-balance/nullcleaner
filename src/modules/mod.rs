pub mod apps;
pub mod browser;
pub mod devtools;
pub mod filesystem;
pub mod graphics;
pub mod privacy;
pub mod registry;
pub mod rules;
pub mod startup;

use crate::core::{CleanMode, ModuleReport};

#[allow(dead_code)]
pub trait CleanerModule {
    fn id(&self) -> u32;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn targets_summary(&self) -> &'static str;
    fn safety_level(&self) -> &'static str;
    fn execute(&self, mode: CleanMode) -> ModuleReport;
}

pub fn try_execute_target_with_report(
    target_id: &str,
    mode: CleanMode,
    report: &mut ModuleReport,
) -> bool {
    let fs = filesystem::FileSystemCleaner::new();
    if fs.clean_target(target_id, mode, report) {
        return true;
    }
    let br = browser::BrowserPrivacyEraser::new();
    if br.clean_target(target_id, mode, report) {
        return true;
    }
    let priv_cleaner = privacy::PrivacyCleaner::new();
    if priv_cleaner.clean_target(target_id, mode, report) {
        return true;
    }
    let gfx = graphics::GraphicsCleaner::new();
    if gfx.clean_target(target_id, mode, report) {
        return true;
    }
    let app_cleaner = apps::AppCacheCleaner::new();
    if app_cleaner.clean_target(target_id, mode, report) {
        return true;
    }
    let dev_cleaner = devtools::DevToolsCleaner::new();
    if dev_cleaner.clean_target(target_id, mode, report) {
        return true;
    }
    let reg = registry::RegistryAnalyzer::new();
    if reg.clean_target(target_id, mode, report) {
        return true;
    }
    rules::execute_target(target_id, mode, report)
}

pub fn try_execute_target(target_id: &str, mode: CleanMode) -> Option<ModuleReport> {
    let mut report = ModuleReport::new(target_id);
    if try_execute_target_with_report(target_id, mode, &mut report) {
        Some(report)
    } else {
        None
    }
}

pub fn execute_target(target_id: &str, mode: CleanMode) -> ModuleReport {
    try_execute_target(target_id, mode).unwrap_or_else(|| ModuleReport::new(target_id))
}

/// Executes a single cleanup target without retaining per-item `details` entries.
pub fn execute_target_summary(target_id: &str, mode: CleanMode) -> ModuleReport {
    let mut report = ModuleReport::summary_only(target_id);
    let _ = try_execute_target_with_report(target_id, mode, &mut report);
    report
}
