use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

use crate::core::cleaner::{CleanResult, clean_directory_contents, secure_delete_file};
use crate::core::{CleanMode, ModuleReport};

use super::discovery::bounded_directory_size;
use super::model::{AppRemnant, AppSource, InstalledApp, RemnantKind};

const SHARED_VENDORS: &[&str] = &[
    "microsoft",
    "microsoft corporation",
    "windows",
    "google",
    "apple",
    "adobe",
    "intel",
    "nvidia",
    "amd",
    "common files",
    "packages",
    "programs",
    "temp",
    "unknown publisher",
];

/// Scans the filesystem and registry for leftover traces of an application.
pub fn scan_app_remnants(app: &InstalledApp) -> Vec<AppRemnant> {
    scan_app_remnants_with_prefix(app, "")
}

/// Scans for application remnants with an optional `HKCU\<reg_prefix>` scope for isolated sandbox testing.
/// Runs independent filesystem, shortcut, registry, service, and scheduled-task scans in parallel.
pub fn scan_app_remnants_with_prefix(app: &InstalledApp, reg_prefix: &str) -> Vec<AppRemnant> {
    let app_tokens = candidate_tokens(&app.display_name);
    let pub_tokens = candidate_tokens(&app.publisher);

    let mut install_remnants = Vec::new();
    let mut local_remnants = Vec::new();
    let mut roaming_remnants = Vec::new();
    let mut progdata_remnants = Vec::new();
    let mut desktop_remnants = Vec::new();
    let mut reg_remnants = Vec::new();
    let mut service_task_remnants = Vec::new();

    std::thread::scope(|s| {
        s.spawn(|| {
            if let Some(install_dir) = &app.install_location
                && install_dir.exists()
                && is_safe_install_location(install_dir)
            {
                let size = bounded_directory_size(install_dir, 4);
                install_remnants.push(AppRemnant {
                    kind: RemnantKind::InstallDirectory,
                    location: install_dir.display().to_string(),
                    path: Some(install_dir.clone()),
                    registry_hive: None,
                    registry_subkey: None,
                    size_bytes: size,
                });
            }
        });

        s.spawn(|| {
            if let Ok(local_appdata) = env::var("LOCALAPPDATA") {
                let mut seen = HashSet::new();
                let base = PathBuf::from(local_appdata);
                collect_appdata_matches(
                    &base,
                    &app_tokens,
                    &pub_tokens,
                    RemnantKind::AppDataLocal,
                    &mut local_remnants,
                    &mut seen,
                );
                let programs_dir = base.join("Programs");
                collect_appdata_matches(
                    &programs_dir,
                    &app_tokens,
                    &pub_tokens,
                    RemnantKind::AppDataLocal,
                    &mut local_remnants,
                    &mut seen,
                );
            }
        });

        s.spawn(|| {
            if let Ok(appdata) = env::var("APPDATA") {
                let mut seen = HashSet::new();
                let base = PathBuf::from(&appdata);
                collect_appdata_matches(
                    &base,
                    &app_tokens,
                    &pub_tokens,
                    RemnantKind::AppDataRoaming,
                    &mut roaming_remnants,
                    &mut seen,
                );
                let start_menu = base.join(r"Microsoft\Windows\Start Menu\Programs");
                collect_shortcut_matches(
                    &start_menu,
                    &app_tokens,
                    &mut roaming_remnants,
                    &mut seen,
                );
            }
        });

        s.spawn(|| {
            if let Ok(program_data) = env::var("PROGRAMDATA") {
                let mut seen = HashSet::new();
                let base = PathBuf::from(&program_data);
                collect_appdata_matches(
                    &base,
                    &app_tokens,
                    &pub_tokens,
                    RemnantKind::ProgramData,
                    &mut progdata_remnants,
                    &mut seen,
                );
                let common_start_menu = base.join(r"Microsoft\Windows\Start Menu\Programs");
                collect_shortcut_matches(
                    &common_start_menu,
                    &app_tokens,
                    &mut progdata_remnants,
                    &mut seen,
                );
            }
        });

        s.spawn(|| {
            if let Ok(user_profile) = env::var("USERPROFILE") {
                let mut seen = HashSet::new();
                let desktop = PathBuf::from(user_profile).join("Desktop");
                collect_shortcut_matches(&desktop, &app_tokens, &mut desktop_remnants, &mut seen);
            }
        });

        s.spawn(|| {
            collect_registry_remnants(app, &app_tokens, &pub_tokens, reg_prefix, &mut reg_remnants);
        });

        s.spawn(|| {
            collect_service_and_task_remnants(app, reg_prefix, &mut service_task_remnants);
        });
    });

    let mut remnants = Vec::new();
    let mut seen_paths = HashSet::new();
    for rem in install_remnants
        .into_iter()
        .chain(local_remnants)
        .chain(roaming_remnants)
        .chain(progdata_remnants)
        .chain(desktop_remnants)
        .chain(reg_remnants)
        .chain(service_task_remnants)
    {
        if let Some(p) = &rem.path
            && !seen_paths.insert(p.to_string_lossy().to_lowercase())
        {
            continue;
        }
        remnants.push(rem);
    }

    remnants
}

fn collect_appdata_matches(
    base: &Path,
    app_tokens: &[String],
    pub_tokens: &[String],
    kind: RemnantKind,
    out: &mut Vec<AppRemnant>,
    seen: &mut HashSet<String>,
) {
    if !base.exists() {
        return;
    }

    // Direct <Base>\<AppName>
    for app_tok in app_tokens {
        if !is_safe_folder_token(app_tok) {
            continue;
        }
        let candidate = base.join(app_tok);
        if candidate.exists() && is_safe_install_location(&candidate) {
            let key = candidate.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                let size = bounded_directory_size(&candidate, 4);
                out.push(AppRemnant {
                    kind,
                    location: candidate.display().to_string(),
                    path: Some(candidate),
                    registry_hive: None,
                    registry_subkey: None,
                    size_bytes: size,
                });
            }
        }
    }

    // Nested <Base>\<Publisher>\<AppName>
    for pub_tok in pub_tokens {
        if pub_tok.is_empty() {
            continue;
        }
        let pub_dir = base.join(pub_tok);
        if !pub_dir.is_dir() {
            continue;
        }
        for app_tok in app_tokens {
            if !is_safe_folder_token(app_tok) {
                continue;
            }
            let candidate = pub_dir.join(app_tok);
            if candidate.exists() && is_safe_install_location(&candidate) {
                let key = candidate.to_string_lossy().to_lowercase();
                if seen.insert(key) {
                    let size = bounded_directory_size(&candidate, 4);
                    out.push(AppRemnant {
                        kind,
                        location: candidate.display().to_string(),
                        path: Some(candidate),
                        registry_hive: None,
                        registry_subkey: None,
                        size_bytes: size,
                    });
                }
            }
        }
    }
}

fn collect_shortcut_matches(
    dir: &Path,
    app_tokens: &[String],
    out: &mut Vec<AppRemnant>,
    seen: &mut HashSet<String>,
) {
    if !dir.is_dir() {
        return;
    }

    for tok in app_tokens {
        if !is_safe_folder_token(tok) {
            continue;
        }
        // Check <Dir>\<AppName>.lnk, <Dir>\<AppName>.url, and <Dir>\<AppName> folder
        for candidate in [
            dir.join(format!("{tok}.lnk")),
            dir.join(format!("{tok}.url")),
            dir.join(tok),
        ] {
            if candidate.exists() {
                let key = candidate.to_string_lossy().to_lowercase();
                if seen.insert(key) {
                    let size = bounded_directory_size(&candidate, 2);
                    out.push(AppRemnant {
                        kind: RemnantKind::Shortcut,
                        location: candidate.display().to_string(),
                        path: Some(candidate),
                        registry_hive: None,
                        registry_subkey: None,
                        size_bytes: size,
                    });
                }
            }
        }
    }
}

fn collect_registry_remnants(
    app: &InstalledApp,
    app_tokens: &[String],
    pub_tokens: &[String],
    reg_prefix: &str,
    out: &mut Vec<AppRemnant>,
) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut seen_reg = HashSet::new();

    // 1. Check if the Uninstall registration key itself still exists
    if !app.registry_subkey.is_empty() {
        let (root, hive_name) = match app.source {
            AppSource::Win32Machine64 | AppSource::Win32Machine32 => (&hklm, "HKLM"),
            AppSource::Win32User | AppSource::WindowsStoreAppX => (&hkcu, "HKCU"),
        };
        if root
            .open_subkey_with_flags(&app.registry_subkey, KEY_READ)
            .is_ok()
        {
            let full = format!("{hive_name}\\{}", app.registry_subkey);
            if seen_reg.insert(full.to_lowercase()) {
                out.push(AppRemnant {
                    kind: RemnantKind::RegistryUninstallKey,
                    location: full,
                    path: None,
                    registry_hive: Some(hive_name.to_string()),
                    registry_subkey: Some(app.registry_subkey.clone()),
                    size_bytes: 0,
                });
            }
        }
    }

    let trimmed_prefix = reg_prefix.trim_matches('\\');
    let software_base = if trimmed_prefix.is_empty() {
        "Software".to_string()
    } else {
        format!("{trimmed_prefix}\\Software")
    };

    // 2. Check HKCU\<prefix>\Software\<AppName> and HKCU\<prefix>\Software\<Publisher>\<AppName>
    for app_tok in app_tokens {
        if !is_safe_folder_token(app_tok) {
            continue;
        }
        let direct_key = format!("{software_base}\\{app_tok}");
        if hkcu.open_subkey_with_flags(&direct_key, KEY_READ).is_ok() {
            let full = format!("HKCU\\{direct_key}");
            if seen_reg.insert(full.to_lowercase()) {
                out.push(AppRemnant {
                    kind: RemnantKind::RegistrySoftwareKey,
                    location: full,
                    path: None,
                    registry_hive: Some("HKCU".to_string()),
                    registry_subkey: Some(direct_key),
                    size_bytes: 0,
                });
            }
        }

        for pub_tok in pub_tokens {
            if pub_tok.is_empty() {
                continue;
            }
            let nested_key = format!("{software_base}\\{pub_tok}\\{app_tok}");
            if hkcu.open_subkey_with_flags(&nested_key, KEY_READ).is_ok() {
                let full = format!("HKCU\\{nested_key}");
                if seen_reg.insert(full.to_lowercase()) {
                    out.push(AppRemnant {
                        kind: RemnantKind::RegistrySoftwareKey,
                        location: full,
                        path: None,
                        registry_hive: Some("HKCU".to_string()),
                        registry_subkey: Some(nested_key),
                        size_bytes: 0,
                    });
                }
            }
        }
    }

    // 3. When running on the live system (no sandbox prefix), also check HKLM\Software\<Publisher>\<AppName>
    if trimmed_prefix.is_empty() {
        for app_tok in app_tokens {
            if !is_safe_folder_token(app_tok) {
                continue;
            }
            for pub_tok in pub_tokens {
                if pub_tok.is_empty() {
                    continue;
                }
                let nested_key = format!("Software\\{pub_tok}\\{app_tok}");
                if hklm.open_subkey_with_flags(&nested_key, KEY_READ).is_ok() {
                    let full = format!("HKLM\\{nested_key}");
                    if seen_reg.insert(full.to_lowercase()) {
                        out.push(AppRemnant {
                            kind: RemnantKind::RegistrySoftwareKey,
                            location: full,
                            path: None,
                            registry_hive: Some("HKLM".to_string()),
                            registry_subkey: Some(nested_key),
                            size_bytes: 0,
                        });
                    }
                }
            }
        }
    }
}

fn collect_service_and_task_remnants(
    app: &InstalledApp,
    reg_prefix: &str,
    out: &mut Vec<AppRemnant>,
) {
    let Some(install_dir) = &app.install_location else {
        return;
    };
    if !is_safe_install_location(install_dir) {
        return;
    }
    let dir_lower = install_dir
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();
    if dir_lower.len() < 5 {
        return;
    }

    // 1. Windows Services pointing inside InstallLocation
    let trimmed_prefix = reg_prefix.trim_matches('\\');
    let (svc_root, hive_name, svc_rel) = if trimmed_prefix.is_empty() {
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            "HKLM",
            r"SYSTEM\CurrentControlSet\Services".to_string(),
        )
    } else {
        (
            RegKey::predef(HKEY_CURRENT_USER),
            "HKCU",
            format!(r"{trimmed_prefix}\Services"),
        )
    };

    if let Ok(services_key) = svc_root.open_subkey_with_flags(&svc_rel, KEY_READ) {
        for svc_name in services_key.enum_keys().flatten() {
            let Ok(svc_sub) = services_key.open_subkey_with_flags(&svc_name, KEY_READ) else {
                continue;
            };
            let Ok(image_path) = svc_sub.get_value::<String, _>("ImagePath") else {
                continue;
            };
            let img_lower = image_path.to_ascii_lowercase();
            if img_lower.contains(&dir_lower) {
                let subkey = format!(r"{svc_rel}\{svc_name}");
                out.push(AppRemnant {
                    kind: RemnantKind::WindowsService,
                    location: format!(r"{hive_name}\{subkey}"),
                    path: None,
                    registry_hive: Some(hive_name.to_string()),
                    registry_subkey: Some(subkey),
                    size_bytes: 0,
                });
            }
        }
    }

    // 2. Scheduled Task XML files referencing InstallLocation (live system only)
    if trimmed_prefix.is_empty()
        && let Ok(windir) = env::var("WINDIR")
    {
        let tasks_dir = PathBuf::from(windir).join(r"System32\Tasks");
        let mut scratch = Vec::new();
        scan_task_dir_for_install(&tasks_dir, &dir_lower, 2, &mut scratch, out);
    }
}

fn contains_ascii_case_insensitive_utf8(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() || haystack.len() < needle_lower.len() {
        return false;
    }
    haystack.windows(needle_lower.len()).any(|w| {
        w.iter()
            .zip(needle_lower)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
    })
}

fn contains_ascii_case_insensitive_utf16le(haystack: &[u8], needle_lower: &[u8]) -> bool {
    let byte_len = needle_lower.len() * 2;
    if needle_lower.is_empty() || haystack.len() < byte_len {
        return false;
    }
    haystack.windows(byte_len).any(|w| {
        w.as_chunks::<2>()
            .0
            .iter()
            .zip(needle_lower)
            .all(|(pair, b)| pair[1] == 0 && pair[0].to_ascii_lowercase() == *b)
    })
}

fn scan_task_dir_for_install(
    dir: &Path,
    install_dir_lower: &str,
    depth: usize,
    scratch: &mut Vec<u8>,
    out: &mut Vec<AppRemnant>,
) {
    use std::io::Read;

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let needle = install_dir_lower.as_bytes();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        if meta.is_dir() {
            if depth > 0 {
                scan_task_dir_for_install(&path, install_dir_lower, depth - 1, scratch, out);
            }
        } else if meta.is_file() && meta.len() <= 256 * 1024 {
            scratch.clear();
            let Ok(mut file) = fs::File::open(&path) else {
                continue;
            };
            if file.read_to_end(scratch).is_err() {
                continue;
            }
            let is_utf16le = scratch.starts_with(&[0xFF, 0xFE]) || scratch.get(1) == Some(&0);
            let matches = if is_utf16le {
                contains_ascii_case_insensitive_utf16le(scratch, needle)
            } else {
                contains_ascii_case_insensitive_utf8(scratch, needle)
            };
            if matches {
                out.push(AppRemnant {
                    kind: RemnantKind::ScheduledTask,
                    location: path.display().to_string(),
                    path: Some(path),
                    registry_hive: None,
                    registry_subkey: None,
                    size_bytes: meta.len(),
                });
            }
        }
    }
}

/// Purges the discovered remnants using `nullcleaner`'s core deletion engine (`Standard` or `SecureZero`).
pub fn purge_app_remnants(
    remnants: &[AppRemnant],
    mode: CleanMode,
) -> (usize, usize, u64, Vec<String>) {
    let mut removed = 0usize;
    let mut failed = 0usize;
    let mut bytes_reclaimed = 0u64;
    let mut removed_locations = Vec::new();

    for rem in remnants {
        if rem.kind.is_registry() {
            if mode == CleanMode::DryRun {
                removed += 1;
                removed_locations.push(rem.location.clone());
                continue;
            }
            let Some(hive) = &rem.registry_hive else {
                failed += 1;
                continue;
            };
            let Some(subkey) = &rem.registry_subkey else {
                failed += 1;
                continue;
            };
            let root = if hive == "HKLM" {
                RegKey::predef(HKEY_LOCAL_MACHINE)
            } else {
                RegKey::predef(HKEY_CURRENT_USER)
            };

            if delete_registry_subkey_tree(&root, subkey) {
                removed += 1;
                removed_locations.push(rem.location.clone());
            } else {
                failed += 1;
            }
        } else if let Some(path) = &rem.path {
            if !path.exists() {
                continue;
            }
            if !is_safe_install_location(path) {
                failed += 1;
                continue;
            }

            if mode == CleanMode::DryRun {
                removed += 1;
                bytes_reclaimed = bytes_reclaimed.saturating_add(rem.size_bytes);
                removed_locations.push(rem.location.clone());
                continue;
            }

            if path.is_dir() {
                let mut report = ModuleReport::new("UninstallerRemnants");
                let allow_all = |_: &Path| true;
                clean_directory_contents(
                    path,
                    true,
                    false,
                    &allow_all,
                    mode,
                    &mut report,
                    "App Remnant",
                );
                let _ = fs::remove_dir_all(path);
                if !path.exists() {
                    removed += 1;
                    bytes_reclaimed =
                        bytes_reclaimed.saturating_add(report.bytes_reclaimed.max(rem.size_bytes));
                    removed_locations.push(rem.location.clone());
                } else {
                    failed += 1;
                }
            } else {
                match secure_delete_file(path, mode) {
                    CleanResult::Cleaned(sz) | CleanResult::DryRunFound(sz) => {
                        removed += 1;
                        bytes_reclaimed = bytes_reclaimed.saturating_add(sz.max(rem.size_bytes));
                        removed_locations.push(rem.location.clone());
                    }
                    _ if !path.exists() => {
                        removed += 1;
                        bytes_reclaimed = bytes_reclaimed.saturating_add(rem.size_bytes);
                        removed_locations.push(rem.location.clone());
                    }
                    _ => {
                        failed += 1;
                    }
                }
            }
        }
    }

    (removed, failed, bytes_reclaimed, removed_locations)
}

fn delete_registry_subkey_tree(root: &RegKey, subkey_path: &str) -> bool {
    let trimmed = subkey_path.trim_matches('\\');
    if let Some((parent_path, leaf_name)) = trimmed.rsplit_once('\\')
        && let Ok(parent_key) = root.open_subkey_with_flags(parent_path, KEY_READ | KEY_WRITE)
    {
        return parent_key.delete_subkey_all(leaf_name).is_ok();
    }
    root.delete_subkey_all(trimmed).is_ok()
}

/// Generates clean folder/registry candidate names from a display name or publisher string.
pub fn candidate_tokens(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "—" {
        return Vec::new();
    }

    let mut out = Vec::new();
    // Strip trailing version numbers or architectures like "(64-bit)" or "v1.2.3"
    let base = trimmed
        .split('(')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string();

    if !base.is_empty() {
        out.push(base.clone());
    }

    // Also include compact no-space variant if multi-word
    let compact: String = base
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if !compact.is_empty()
        && !out
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&compact))
    {
        out.push(compact);
    }

    out
}

pub fn is_safe_folder_token(token: &str) -> bool {
    let clean = token.trim();
    if clean.len() < 3 {
        return false;
    }
    if clean.contains("..") || clean.contains('\\') || clean.contains('/') || clean.contains(':') {
        return false;
    }
    let lower = clean.to_ascii_lowercase();
    !SHARED_VENDORS.contains(&lower.as_str())
}

pub fn is_safe_install_location(path: &Path) -> bool {
    // Must have at least 3 path components (e.g. C:\Program Files\VendorApp)
    let components_count = path.components().count();
    if components_count < 3 {
        return false;
    }

    let lower = path
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();

    const PROTECTED_EXACT: &[&str] = &[
        "c:",
        "c:\\windows",
        "c:\\windows\\system32",
        "c:\\windows\\syswow64",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata",
        "c:\\users",
    ];
    if PROTECTED_EXACT.contains(&lower.as_str()) {
        return false;
    }

    // Never allow deleting top-level environment roots directly
    for env_key in [
        "LOCALAPPDATA",
        "APPDATA",
        "PROGRAMDATA",
        "USERPROFILE",
        "WINDIR",
    ] {
        if let Ok(val) = env::var(env_key) {
            let env_clean = val.trim_end_matches(['\\', '/']).to_ascii_lowercase();
            if !env_clean.is_empty() && lower == env_clean {
                return false;
            }
        }
    }

    if let Some(leaf) = path.file_name().and_then(|s| s.to_str()) {
        let leaf_lower = leaf.to_ascii_lowercase();
        if SHARED_VENDORS.contains(&leaf_lower.as_str()) {
            return false;
        }
    }

    true
}
