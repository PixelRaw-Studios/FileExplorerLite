use crate::models::{CustomTheme, PinItem, Settings};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Some(cfg) = dirs::config_dir() {
        cfg.join("FileExplorerLite")
    } else {
        PathBuf::from(".file_explorer_lite")
    }
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

/// Load settings with automatic `.bak` fallback if the primary file is corrupted.
/// Returns `(Settings, was_first_run, was_repaired)`.
pub fn load_settings(is_low_end: bool) -> (Settings, bool, bool) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let primary = settings_file();
    let backup = dir.join("settings.json.bak");

    let mut corrupt = false;
    for (idx, path) in [&primary, &backup].iter().enumerate() {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                if val.is_object() {
                    let s = parse_settings_value(&val);
                    let repaired = idx == 1;
                    if repaired {
                        let _ = fs::copy(path, &primary);
                    }
                    return (s, false, repaired);
                }
            }
            corrupt = true;
            if idx == 0 {
                let ts = chrono::Utc::now().timestamp();
                let _ = fs::rename(path, dir.join(format!("settings.json.corrupt-{}", ts)));
            }
        }
    }

    let mut def = Settings::default();
    if is_low_end {
        def.theme = "macos-sonoma".to_string();
        def.perf = true;
    } else {
        def.theme = "macos-sequoia".to_string();
        def.perf = false;
    }
    let _ = save_settings(&def);
    (def, true, corrupt)
}

/// Atomic save: write `.tmp`, copy old to `.bak`, rename `.tmp` over `settings.json`.
pub fn save_settings(s: &Settings) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let primary = settings_file();
    let backup = dir.join("settings.json.bak");
    let tmp = dir.join("settings.json.tmp");

    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if primary.exists() {
        let _ = fs::copy(&primary, &backup);
    }
    fs::rename(&tmp, &primary).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn reset_settings(is_low_end: bool) -> Settings {
    let primary = settings_file();
    if primary.exists() {
        let _ = fs::copy(&primary, data_dir().join("settings.json.before-reset"));
    }
    let mut def = Settings::default();
    if is_low_end {
        def.theme = "macos-sonoma".to_string();
        def.perf = true;
    }
    let _ = save_settings(&def);
    def
}

/// Export profile in v2 format compatible with File Explorer Lite web/C# versions.
pub fn export_profile_to_file(s: &Settings, path: &Path) -> Result<(), String> {
    let pkg = serde_json::json!({
        "app": "FileExplorerLite",
        "format": 2,
        "exported": chrono::Utc::now().to_rfc3339(),
        "settings": s,
    });
    let text = serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

/// Import profile from v2 (`{ settings: {...} }`), direct settings JSON, or legacy v1 format.
pub fn import_profile_from_file(path: &Path) -> Result<Settings, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Could not read file: {}", e))?;
    let root: Value =
        serde_json::from_str(&text).map_err(|_| "Not a valid JSON profile file".to_string())?;
    let obj = if let Some(inner) = root.get("settings").filter(|v| v.is_object()) {
        inner
    } else if root.is_object() {
        &root
    } else {
        return Err("This is not a valid profile file".to_string());
    };
    Ok(parse_settings_value(obj))
}

pub fn parse_settings_value(val: &Value) -> Settings {
    // Support legacy v1 format keys (`visualTheme`, `guiIcons`, `quickAccessPins`, etc.)
    if val.get("visualTheme").is_some()
        || val.get("guiIcons").is_some()
        || val.get("quickAccessPins").is_some()
    {
        let mut s = Settings::default();
        if let Some(vt) = val.get("visualTheme").and_then(|v| v.as_str()) {
            s.theme = match vt {
                "default" | "dark" | "neon" | "liquid" => vt.to_string(),
                _ => "aesthetic".to_string(),
            };
        }
        if let Some(it) = val.get("theme").and_then(|v| v.as_str()) {
            if matches!(it, "fluid" | "minimal" | "cyber") {
                s.icon_theme = it.to_string();
            }
        }
        if let Some(fc) = val.get("fontColor").and_then(|v| v.as_str()) {
            s.font_color = fc.to_string();
            s.font_auto = false;
        }
        if let Some(m) = val.get("guiIcons").and_then(|v| v.as_object()) {
            for (k, v) in m {
                if let Some(vs) = v.as_str() {
                    s.ext_icons.insert(k.clone(), vs.to_string());
                }
            }
        }
        if let Some(m) = val.get("worldwideIcons").and_then(|v| v.as_object()) {
            for (k, v) in m {
                if let Some(vs) = v.as_str() {
                    s.ww_icons.insert(k.clone(), vs.to_string());
                }
            }
        }
        if let Some(m) = val.get("specificIcons").and_then(|v| v.as_object()) {
            for (k, v) in m {
                if let Some(vs) = v.as_str() {
                    s.path_icons.insert(k.clone(), vs.to_string());
                }
            }
        }
        if let Some(arr) = val.get("quickAccessPins").and_then(|v| v.as_array()) {
            for p in arr {
                if let (Some(n), Some(pa)) = (
                    p.get("name").and_then(|v| v.as_str()),
                    p.get("path").and_then(|v| v.as_str()),
                ) {
                    s.pins.push(PinItem {
                        name: n.to_string(),
                        path: pa.to_string(),
                    });
                }
            }
        }
        return s;
    }

    let mut s: Settings = serde_json::from_value(val.clone()).unwrap_or_default();
    // Sanitize bounds
    s.sidebar_w = s.sidebar_w.clamp(160.0, 450.0);
    s.panel_a = s.panel_a.clamp(0.3, 1.0);
    s.opacity = s.opacity.clamp(0.05, 0.95);
    s.liquid = s.liquid.clamp(0.05, 0.45);
    s.neon = s.neon.clamp(0.2, 1.0);
    s.custom_themes.truncate(30);
    for ct in &mut s.custom_themes {
        sanitize_custom_theme(ct);
    }
    s
}

pub fn sanitize_custom_theme(ct: &mut CustomTheme) {
    ct.name = ct
        .name
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\' | ';' | '{' | '}'))
        .take(24)
        .collect::<String>()
        .trim()
        .to_string();
    if ct.name.is_empty() {
        ct.name = "My theme".to_string();
    }
    ct.ang = ct.ang.clamp(0.0, 360.0);
    ct.pa = ct.pa.clamp(0.3, 1.0);
    ct.radius = ct.radius.clamp(0.0, 28.0);
    ct.size = ct.size.clamp(11.0, 16.0);
    if !matches!(ct.dens.as_str(), "compact" | "normal" | "roomy") {
        ct.dens = "normal".to_string();
    }
}

/// Return a per-user random IPC token stored in `data_dir()/ipc.token` so only
/// same-user processes can control the background server or GUI IPC listener.
pub fn get_or_create_ipc_token() -> String {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let tok_path = dir.join("ipc.token");
    if let Ok(existing) = fs::read_to_string(&tok_path) {
        let t = existing.trim();
        if t.len() >= 16 && t.chars().all(|c| c.is_ascii_hexdigit()) {
            return t.to_string();
        }
    }
    use std::hash::{BuildHasher, Hasher};
    let h1 = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let h2 = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let tok = format!("{:016x}{:016x}", h1, h2);
    let _ = fs::write(&tok_path, &tok);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tok_path, fs::Permissions::from_mode(0o600));
    }
    tok
}

pub fn format_ipc_message(token: &str, cmd: &str) -> String {
    format!(
        "TOK:{}|{}
",
        token, cmd
    )
}

pub fn parse_ipc_message<'a>(raw: &'a str, expected_token: &str) -> Option<&'a str> {
    let line = raw.lines().next()?.trim();
    let rest = line.strip_prefix("TOK:")?;
    let (tok, cmd) = rest.split_once('|')?;
    if tok.len() >= 16 && tok == expected_token {
        Some(cmd.trim())
    } else {
        None
    }
}
