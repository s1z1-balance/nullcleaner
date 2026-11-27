//! Windows Startup Manager: enumerates and toggles startup entries via `StartupApproved`.

use serde::Serialize;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_BINARY};

const RUN_REL: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_ONCE_REL: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
const STARTUP_APPROVED_RUN_REL: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[derive(Debug, Clone, Serialize)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub source: String,
    pub enabled: bool,
}

fn scoped_path(prefix: &str, rel: &str) -> String {
    let trimmed = prefix.trim_matches('\\');
    if trimmed.is_empty() {
        rel.to_string()
    } else {
        format!(r"{trimmed}\{rel}")
    }
}

fn read_approved_map(root: &RegKey, subkey: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
        return map;
    };
    for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
        if let Some(&first_byte) = val.bytes.first() {
            // Windows StartupApproved: 0x02 / 0x06 = enabled, 0x03 / 0x01 / 0x05 = disabled
            let enabled = first_byte == 0x02 || first_byte == 0x06 || first_byte == 0x00;
            map.insert(name.to_ascii_lowercase(), enabled);
        }
    }
    map
}

/// Lists active and disabled startup items across HKCU Run/RunOnce, HKLM Run, and Startup folder.
pub fn list_startup_items(reg_prefix: &str) -> Vec<StartupEntry> {
    let mut items = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    let hkcu_approved = read_approved_map(&hkcu, &scoped_path(reg_prefix, STARTUP_APPROVED_RUN_REL));
    for (rel, label) in [
        (RUN_REL, "HKCU\\Run"),
        (RUN_ONCE_REL, "HKCU\\RunOnce"),
    ] {
        if let Ok(key) = hkcu.open_subkey_with_flags(scoped_path(reg_prefix, rel), KEY_READ) {
            for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                let enabled = hkcu_approved
                    .get(&name.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(true);
                items.push(StartupEntry {
                    name,
                    command: val.to_string(),
                    source: label.to_string(),
                    enabled,
                });
            }
        }
    }

    if reg_prefix.trim_matches('\\').is_empty() {
        let hklm_approved = read_approved_map(&hklm, STARTUP_APPROVED_RUN_REL);
        if let Ok(key) = hklm.open_subkey_with_flags(RUN_REL, KEY_READ) {
            for (name, val) in key.enum_values().filter_map(|v| v.ok()) {
                let enabled = hklm_approved
                    .get(&name.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(true);
                items.push(StartupEntry {
                    name,
                    command: val.to_string(),
                    source: "HKLM\\Run".to_string(),
                    enabled,
                });
            }
        }

        if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
            let startup_dir = appdata.join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            if let Ok(entries) = fs::read_dir(startup_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.eq_ignore_ascii_case("desktop.ini") {
                            items.push(StartupEntry {
                                name,
                                command: path.display().to_string(),
                                source: "Startup Folder".to_string(),
                                enabled: true,
                            });
                        }
                    }
                }
            }
        }
    }

    items
}

/// Safely enables or disables a startup `Run` entry via Windows' native `StartupApproved\Run` key.
pub fn set_startup_enabled(reg_prefix: &str, entry_name: &str, enabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = scoped_path(reg_prefix, STARTUP_APPROVED_RUN_REL);
    let (key, _) = hkcu
        .create_subkey_with_flags(&path, KEY_READ | KEY_WRITE)
        .map_err(|e| format!("failed to open StartupApproved key '{path}': {e}"))?;

    let state_byte: u8 = if enabled { 0x02 } else { 0x03 };
    let bytes: [u8; 12] = [state_byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let reg_val = winreg::RegValue {
        bytes: bytes.to_vec().into(),
        vtype: REG_BINARY,
    };
    key.set_raw_value(entry_name, &reg_val)
        .map_err(|e| format!("failed to update StartupApproved entry '{entry_name}': {e}"))
}
