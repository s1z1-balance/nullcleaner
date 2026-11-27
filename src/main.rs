#![cfg_attr(not(feature = "cli"), windows_subsystem = "windows")]

pub mod bloat;
mod core;
mod modules;
#[cfg(test)]
mod tests;
mod ui;
pub mod uninstaller;
mod updater;

use core::cleaner::{CleanOptions, set_global_clean_options};
use core::ui::{
    TerminalTheme, init_terminal, render_launcher_header, render_module_card,
    render_module_summary, render_suite_summary,
};
use core::{CleanMode, SuiteReport};
use modules::CleanerModule;
use modules::browser::BrowserPrivacyEraser;
use modules::filesystem::FileSystemCleaner;
use modules::registry::{RegistryAnalyzer, default_registry_backup_dir};
use modules::startup;
use std::env;
use std::io::{self, BufRead, Write};

fn print_help() {
    println!(
        r#"
nullcleaner
Usage: nullcleaner [OPTIONS]

Options:
  --gui                     Launch nullcleaner GUI [Default]
  --cli, -i                 Launch interactive terminal menu
  -s, --scan, --dry-run     Run in preview mode (scan only, no deletion)
  -c, --clean               Execute standard file deletion
  -z, --secure              Execute secure data sanitization (zero-fill wipe)
  -m, --module <NAME|ID>    Target specific module:
                              1, fs, filesystem    File System Purifier
                              2, browser           Browser Privacy Eraser
                              3, registry          Registry Analyzer & Verifier
                              privacy, graphics, apps, devtools
                              all                  Run all modules sequentially [Default]
  --age-days <N>            Only scan/clean files modified at least N days ago
  --exclude <PATTERN>       Exclude paths matching substring (repeatable)
  --reboot-locked           Queue locked files for deletion on next Windows reboot
  --backup-reg              Export deleted registry keys to .reg backup before cleaning
  --json                    Emit machine-readable JSON output (implies clean stdout)
  --startup-list            List Windows startup entries and their enabled state
  --startup-enable <NAME>   Enable a Windows startup Run entry via StartupApproved
  --startup-disable <NAME>  Disable a Windows startup Run entry via StartupApproved
  --uninstall-list          List installed Win32/AppX applications
  --bloat-list              List detected removable Windows bloatware items
  --winsxs-cleanup          Run DISM StartComponentCleanup (requires admin)
  -v, --verbose             Print individual item paths
  -h, --help                Show this help screen
"#
    );
}

fn run_pipeline(
    modules: &[Box<dyn CleanerModule>],
    mode: CleanMode,
    verbose: bool,
    json_output: bool,
) -> SuiteReport {
    if !json_output {
        render_launcher_header(mode);
        for m in modules {
            render_module_card(
                m.id(),
                m.name(),
                "QUEUED",
                m.targets_summary(),
                m.safety_level(),
            );
        }
        println!();
    }

    let mut suite_report = SuiteReport::default();

    for m in modules {
        if !json_output {
            println!(
                "  {}▶ Executing [{}]: {}{}...",
                TerminalTheme::ACCENT_CYAN,
                m.id(),
                m.name(),
                TerminalTheme::RESET
            );
        }

        let report = m.execute(mode);

        if !json_output {
            render_module_summary(&report);
            if verbose && !report.details.is_empty() {
                println!(
                    "    {}Detailed Entries (sample):{}",
                    TerminalTheme::DIM,
                    TerminalTheme::RESET
                );
                for (idx, item) in report.details.iter().take(15).enumerate() {
                    println!(
                        "      [{:>2}] {:?} | {:<12} | {} [{}]",
                        idx + 1,
                        item.status,
                        core::ui::format_bytes(item.size_bytes),
                        item.path.display(),
                        item.description
                    );
                }
                if report.details.len() > 15 {
                    println!("      ... and {} more items", report.details.len() - 15);
                }
            }
            println!();
        }

        suite_report.add_report(report);
    }

    if json_output {
        match serde_json::to_string_pretty(&suite_report) {
            Ok(json) => println!("{json}"),
            Err(err) => eprintln!("JSON serialization error: {err}"),
        }
    } else {
        render_suite_summary(&suite_report, mode);
    }
    suite_report
}

fn interactive_menu() {
    render_launcher_header(CleanMode::DryRun);

    let fs_module = FileSystemCleaner::new();
    let browser_module = BrowserPrivacyEraser::new();
    let reg_module = RegistryAnalyzer::new();

    render_module_card(
        1,
        fs_module.name(),
        "ACTIVE",
        fs_module.targets_summary(),
        fs_module.safety_level(),
    );
    render_module_card(
        2,
        browser_module.name(),
        "ACTIVE",
        browser_module.targets_summary(),
        browser_module.safety_level(),
    );
    render_module_card(
        3,
        reg_module.name(),
        "GUARDED",
        reg_module.targets_summary(),
        reg_module.safety_level(),
    );

    println!();
    println!(
        "{}  Available Operations:{}",
        TerminalTheme::BOLD,
        TerminalTheme::RESET
    );
    println!(
        "    {} [S]{} Scan & Preview All Modules (Safe Audit)",
        TerminalTheme::ACCENT_CYAN,
        TerminalTheme::RESET
    );
    println!(
        "    {} [C]{} Standard Purge All Modules",
        TerminalTheme::ACCENT_EMERALD,
        TerminalTheme::RESET
    );
    println!(
        "    {} [Z]{} Secure Purge (Zero-Fill Sanitization)",
        TerminalTheme::ACCENT_AMBER,
        TerminalTheme::RESET
    );
    println!(
        "    {} [1]{} Purge File System Only",
        TerminalTheme::FG_WHITE,
        TerminalTheme::RESET
    );
    println!(
        "    {} [2]{} Purge Browser Privacy Only",
        TerminalTheme::FG_WHITE,
        TerminalTheme::RESET
    );
    println!(
        "    {} [3]{} Audit Registry Integrity Only",
        TerminalTheme::FG_WHITE,
        TerminalTheme::RESET
    );
    println!(
        "    {} [Q]{} Quit",
        TerminalTheme::FG_MUTED,
        TerminalTheme::RESET
    );
    println!();
    print!(
        "  {}Select Action [S/C/Z/1/2/3/Q]:{} ",
        TerminalTheme::BOLD,
        TerminalTheme::RESET
    );
    let _ = io::stdout().flush();

    let mut input = String::new();
    let stdin = io::stdin();
    if stdin.lock().read_line(&mut input).is_err() {
        return;
    }

    let choice = input.trim().to_uppercase();
    match choice.as_str() {
        "S" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![
                Box::new(FileSystemCleaner::new()),
                Box::new(BrowserPrivacyEraser::new()),
                Box::new(RegistryAnalyzer::new()),
            ];
            run_pipeline(&modules, CleanMode::DryRun, true, false);
        }
        "C" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![
                Box::new(FileSystemCleaner::new()),
                Box::new(BrowserPrivacyEraser::new()),
                Box::new(RegistryAnalyzer::new()),
            ];
            run_pipeline(&modules, CleanMode::Standard, false, false);
        }
        "Z" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![
                Box::new(FileSystemCleaner::new()),
                Box::new(BrowserPrivacyEraser::new()),
                Box::new(RegistryAnalyzer::new()),
            ];
            run_pipeline(&modules, CleanMode::SecureZero, false, false);
        }
        "1" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![Box::new(FileSystemCleaner::new())];
            run_pipeline(&modules, CleanMode::Standard, true, false);
        }
        "2" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![Box::new(BrowserPrivacyEraser::new())];
            run_pipeline(&modules, CleanMode::Standard, true, false);
        }
        "3" => {
            let modules: Vec<Box<dyn CleanerModule>> = vec![Box::new(RegistryAnalyzer::new())];
            run_pipeline(&modules, CleanMode::DryRun, true, false);
        }
        "Q" => {
            println!("Exiting nullcleaner.");
        }
        _ => {
            println!("Defaulting to Preview Scan...");
            let modules: Vec<Box<dyn CleanerModule>> = vec![
                Box::new(FileSystemCleaner::new()),
                Box::new(BrowserPrivacyEraser::new()),
                Box::new(RegistryAnalyzer::new()),
            ];
            run_pipeline(&modules, CleanMode::DryRun, false, false);
        }
    }
}

fn build_registry_analyzer(backup_reg: bool) -> RegistryAnalyzer {
    let mut reg = RegistryAnalyzer::new();
    if backup_reg && let Some(dir) = default_registry_backup_dir() {
        reg = reg.with_backup_dir(dir);
    }
    reg
}

fn main() {
    init_terminal();

    let args: Vec<String> = env::args().collect();

    // Default to launching native GUI if no arguments or explicit --gui
    if args.len() <= 1 || args.iter().any(|a| a == "--gui") {
        ui::launch_gui();
        return;
    }

    if args.iter().any(|a| a == "--cli" || a == "-i") {
        interactive_menu();
        return;
    }

    let mut mode = CleanMode::DryRun;
    let mut selected_module = "all".to_string();
    let mut verbose = false;
    let mut json_output = false;
    let mut backup_reg = false;
    let mut clean_opts = CleanOptions::default();

    let mut list_startup = false;
    let mut startup_toggle: Option<(String, bool)> = None;
    let mut list_apps = false;
    let mut list_bloat = false;
    let mut winsxs_cleanup = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-s" | "--scan" | "--dry-run" => mode = CleanMode::DryRun,
            "-c" | "--clean" => mode = CleanMode::Standard,
            "-z" | "--secure" => mode = CleanMode::SecureZero,
            "-v" | "--verbose" => verbose = true,
            "--json" => json_output = true,
            "--reboot-locked" => clean_opts.schedule_locked_on_reboot = true,
            "--backup-reg" => backup_reg = true,
            "--startup-list" => list_startup = true,
            "--uninstall-list" => list_apps = true,
            "--bloat-list" => list_bloat = true,
            "--winsxs-cleanup" => winsxs_cleanup = true,
            "--startup-enable" => {
                if i + 1 < args.len() {
                    startup_toggle = Some((args[i + 1].clone(), true));
                    i += 1;
                }
            }
            "--startup-disable" => {
                if i + 1 < args.len() {
                    startup_toggle = Some((args[i + 1].clone(), false));
                    i += 1;
                }
            }
            "--age-days" => {
                if i + 1 < args.len() {
                    match args[i + 1].parse::<u64>() {
                        Ok(days) => clean_opts.min_age_days = Some(days),
                        Err(_) => {
                            eprintln!("Invalid --age-days value: {}", args[i + 1]);
                            return;
                        }
                    }
                    i += 1;
                }
            }
            "--exclude" => {
                if i + 1 < args.len() {
                    clean_opts.exclusions.push(args[i + 1].clone());
                    i += 1;
                }
            }
            "-m" | "--module" => {
                if i + 1 < args.len() {
                    selected_module = args[i + 1].to_lowercase();
                    i += 1;
                }
            }
            other => {
                eprintln!("Unknown argument: {other}. Use --help for usage instructions.");
                return;
            }
        }
        i += 1;
    }

    set_global_clean_options(clean_opts);
    core::set_global_skip_details(!verbose);

    if list_startup {
        let items = startup::list_startup_items("");
        if json_output {
            println!(
                "{}",
                serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
            );
        } else {
            for item in items {
                println!(
                    "[{}] {} | {} -> {}",
                    if item.enabled { "ENABLED" } else { "DISABLED" },
                    item.source,
                    item.name,
                    item.command
                );
            }
        }
        return;
    }

    if let Some((name, enabled)) = startup_toggle {
        match startup::set_startup_enabled("", &name, enabled) {
            Ok(()) => println!(
                "Startup entry '{name}' is now {}.",
                if enabled { "ENABLED" } else { "DISABLED" }
            ),
            Err(err) => eprintln!("Failed to update startup entry '{name}': {err}"),
        }
        return;
    }

    if list_apps {
        let apps = uninstaller::scan_installed_apps();
        if json_output {
            let summary: Vec<serde_json::Value> = apps
                .iter()
                .map(|a| {
                    serde_json::json!({
                        "id": a.id,
                        "name": a.display_name,
                        "version": a.display_version,
                        "publisher": a.publisher,
                        "size_bytes": a.estimated_size_bytes,
                        "source": a.source.badge_label(),
                        "installer": a.installer_kind.label(),
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "[]".to_string())
            );
        } else {
            for a in apps {
                println!(
                    "[{}] {} ({}) - {}",
                    a.source.badge_label(),
                    a.display_name,
                    a.display_version,
                    core::ui::format_bytes(a.estimated_size_bytes)
                );
            }
        }
        return;
    }

    if list_bloat {
        let items = bloat::scan_bloatware();
        if json_output {
            let summary: Vec<serde_json::Value> = items
                .iter()
                .map(|b| {
                    serde_json::json!({
                        "id": b.id,
                        "name": b.name,
                        "category": b.category.label(),
                        "risk": b.risk.label(),
                        "description": b.description,
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "[]".to_string())
            );
        } else {
            for b in items {
                println!(
                    "[{} | {}] {} - {}",
                    b.risk.label(),
                    b.category.label(),
                    b.name,
                    b.description
                );
            }
        }
        return;
    }

    if winsxs_cleanup {
        match FileSystemCleaner::run_winsxs_cleanup() {
            Ok(msg) => println!("{msg}"),
            Err(err) => eprintln!("WinSxS cleanup failed: {err}"),
        }
        return;
    }

    let mut modules: Vec<Box<dyn CleanerModule>> = Vec::new();

    match selected_module.as_str() {
        "1" | "fs" | "filesystem" => {
            modules.push(Box::new(FileSystemCleaner::new()));
        }
        "2" | "browser" => {
            modules.push(Box::new(BrowserPrivacyEraser::new()));
        }
        "privacy" => {
            modules.push(Box::new(modules::privacy::PrivacyCleaner::new()));
        }
        "graphics" => {
            modules.push(Box::new(modules::graphics::GraphicsCleaner::new()));
        }
        "apps" => {
            modules.push(Box::new(modules::apps::AppCacheCleaner::new()));
        }
        "dev" | "devtools" => {
            modules.push(Box::new(modules::devtools::DevToolsCleaner::new()));
        }
        "3" | "registry" => {
            modules.push(Box::new(build_registry_analyzer(backup_reg)));
        }
        "all" => {
            modules.push(Box::new(FileSystemCleaner::new()));
            modules.push(Box::new(BrowserPrivacyEraser::new()));
            modules.push(Box::new(modules::privacy::PrivacyCleaner::new()));
            modules.push(Box::new(modules::graphics::GraphicsCleaner::new()));
            modules.push(Box::new(modules::apps::AppCacheCleaner::new()));
            modules.push(Box::new(modules::devtools::DevToolsCleaner::new()));
            modules.push(Box::new(build_registry_analyzer(backup_reg)));
        }
        other => {
            let is_safe_rule = modules::rules::catalog()
                .map(|catalog| catalog.rules.iter().any(|rule| rule.id == other))
                .unwrap_or(false);
            if is_safe_rule {
                let report = modules::execute_target(other, mode);
                let mut suite = SuiteReport::default();
                suite.add_report(report);
                if json_output {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&suite).unwrap_or_else(|_| "{}".to_string())
                    );
                } else {
                    render_launcher_header(mode);
                    if let Some(first) = suite.module_reports.first() {
                        render_module_summary(first);
                    }
                    render_suite_summary(&suite, mode);
                }
                return;
            }
            eprintln!(
                "Unknown module or rule: '{other}'. Choose from: 1, 2, 3, fs, browser, privacy, graphics, apps, devtools, registry, all, or a safe-rule ID"
            );
            return;
        }
    }

    run_pipeline(&modules, mode, verbose, json_output);
}
