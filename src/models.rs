use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ext: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub is_hidden: bool,
    pub deleted: Option<String>,
    pub origin: Option<String>,
    pub where_dir: Option<String>,
}

impl FileEntry {
    pub fn type_label(&self) -> String {
        if self.is_dir {
            "File folder".to_string()
        } else if !self.ext.is_empty() {
            format!("{} file", self.ext.to_uppercase())
        } else {
            "File".to_string()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DriveInfo {
    pub letter: String,
    pub mounted: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub drive_type: u32, // 2=removable, 3=fixed, 4=network, 5=cdrom
}

#[derive(Clone, Debug)]
pub struct SpecialFolders {
    pub home: String,
    pub desktop: String,
    pub downloads: String,
    pub documents: String,
    pub pictures: String,
    pub music: String,
    pub videos: String,
    #[allow(dead_code)]
    pub sys_drive: String,
    pub recycle_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PinItem {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CustomTheme {
    pub name: String,
    pub accent: String,
    pub bg: String,
    pub side: String,
    pub text: String,
    pub g1: String,
    pub g2: String,
    pub ang: f32,
    pub pa: f32,
    pub radius: f32,
    pub font: usize,
    pub size: f32,
    pub dens: String, // "compact" | "normal" | "roomy"
}

impl Default for CustomTheme {
    fn default() -> Self {
        Self {
            name: "My theme".to_string(),
            accent: "#5ab4ff".to_string(),
            bg: "#17181c".to_string(),
            side: "#1d1e23".to_string(),
            text: "#f2f3f5".to_string(),
            g1: "#252d3f".to_string(),
            g2: "#0d0f14".to_string(),
            ang: 135.0,
            pa: 0.80,
            radius: 12.0,
            font: 0,
            size: 13.0,
            dens: "normal".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct IconCustom {
    pub primary: String,
    pub folder: String,
}

impl Default for IconCustom {
    fn default() -> Self {
        Self {
            primary: "#7cc4ff".to_string(),
            folder: "#ffca28".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub custom_themes: Vec<CustomTheme>,
    pub icon_custom: IconCustom,
    pub home_color_mode: String, // "each" | "accent" | "custom"
    pub home_color: String,
    pub home_size: String,  // "small" | "normal" | "large"
    pub home_style: String, // 20 styles
    pub theme: String,
    pub panel_auto: bool,
    pub panel_a: f32,
    pub blur_enabled: bool,
    pub blur_opacity: f32,
    pub card_opacity: f32,
    pub card_blur: f32,
    pub perf: bool,
    pub view: String, // "details" | "grid"
    pub opacity: f32,
    pub liquid: f32,
    pub neon: f32,
    pub wallpaper: String,
    pub font_color: String,
    pub icon_theme: String,
    pub font_auto: bool,
    pub show_hidden: bool,
    pub hide_extensions: bool,
    pub use_shell_icons: bool,
    pub sidebar_w: f32,
    pub pins: Vec<PinItem>,
    pub ext_icons: HashMap<String, String>,
    pub ww_icons: HashMap<String, String>,
    pub path_icons: HashMap<String, String>,
    pub startup: bool,
    pub run_in_background: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            custom_themes: Vec::new(),
            icon_custom: IconCustom::default(),
            home_color_mode: "each".to_string(),
            home_color: "#3b82f6".to_string(),
            home_size: "normal".to_string(),
            home_style: "tile".to_string(),
            theme: "macos-liquid-dark".to_string(),
            panel_auto: true,
            panel_a: 0.85,
            blur_enabled: true,
            blur_opacity: 0.90,
            card_opacity: 0.72,
            card_blur: 0.50,
            perf: false,
            view: "details".to_string(),
            opacity: 0.2,
            liquid: 0.15,
            neon: 0.8,
            wallpaper: String::new(),
            font_color: "#ffffff".to_string(),
            icon_theme: "auto".to_string(),
            font_auto: true,
            show_hidden: false,
            hide_extensions: false,
            use_shell_icons: true,
            sidebar_w: 240.0,
            pins: Vec::new(),
            ext_icons: HashMap::new(),
            ww_icons: HashMap::new(),
            path_icons: HashMap::new(),
            startup: false,
            run_in_background: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Mtime,
    Ext,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipAction {
    Copy,
    Cut,
}

#[derive(Clone, Debug)]
pub struct ClipboardState {
    pub action: ClipAction,
    pub paths: Vec<String>,
    pub set: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct TabState {
    pub id: u64,
    pub path: String,
    pub hist: Vec<String>,
    pub fwd: Vec<String>,
    pub items: Vec<FileEntry>,
    pub view: Vec<FileEntry>,
    pub selected: HashSet<String>,
    pub anchor: Option<usize>,
    pub sort_key: SortKey,
    pub sort_dir: i32, // 1 asc, -1 desc
    pub recycle: bool,
    pub search: Option<String>,
    pub loading: bool,
    pub req_id: u64,
}

impl TabState {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            path: "Home".to_string(),
            hist: Vec::new(),
            fwd: Vec::new(),
            items: Vec::new(),
            view: Vec::new(),
            selected: HashSet::new(),
            anchor: None,
            sort_key: SortKey::Name,
            sort_dir: 1,
            recycle: false,
            search: None,
            loading: false,
            req_id: 0,
        }
    }

    pub fn title(&self) -> String {
        if self.path == "Home" {
            "Home".to_string()
        } else {
            base_name(&self.path)
        }
    }
}

#[derive(Clone, Debug)]
pub struct PropertiesData {
    pub name: String,
    pub path: String,
    pub type_label: String,
    pub location: String,
    pub size: u64,
    pub size_on_disk: u64,
    pub files: u64,
    pub folders: u64,
    pub partial: bool,
    pub created: String,
    pub modified: String,
    pub is_dir: bool,
    pub loading: bool,
}

#[derive(Clone, Debug)]
pub struct BigFileEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct OpProgress {
    pub active: bool,
    pub title: String,
    pub pct: u8,
    pub detail: String,
    pub speed_label: String,
    pub speed_samples: Vec<f32>,
    pub speed_peak: f32,
    pub speed_is_items: bool,
}

impl Default for OpProgress {
    fn default() -> Self {
        Self {
            active: false,
            title: String::new(),
            pct: 0,
            detail: String::new(),
            speed_label: String::new(),
            speed_samples: Vec::new(),
            speed_peak: 1.0,
            speed_is_items: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DialogKind {
    Confirm {
        message: String,
        danger: bool,
        ok_label: String,
        action: PendingAction,
    },
    Prompt {
        title: String,
        value: String,
        select_base: bool,
        action: PendingAction,
    },
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum PendingAction {
    Delete { paths: Vec<String>, permanent: bool },
    EmptyRecycleBin,
    CreateFolder,
    CreateFile,
    Rename { old_path: String },
    ChangeIcon { path: String },
    ResetSettings,
    DeleteCustomTheme { name: String },
    RunRepair { tasks: Vec<(String, String)> },
    Elevate,
    ExportProfile,
    ImportProfile,
    PickWallpaper,
    PickWwIcon { key: String },
    PickExtIcon { ext: String },
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub message: String,
    pub is_error: bool,
    pub created: Instant,
    pub duration_secs: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TextViewerState {
    pub open: bool,
    pub title: String,
    pub path: String,
    pub content: String,
    pub truncated: bool,
    pub loading: bool,
}

#[derive(Debug)]
pub enum BgEvent {
    DrivesLoaded {
        drives: Vec<DriveInfo>,
        complete: bool,
    },
    DirLoaded {
        tab_id: u64,
        req_id: u64,
        path: String,
        recycle: bool,
        result: Result<Vec<FileEntry>, String>,
    },
    SearchDone {
        tab_id: u64,
        req_id: u64,
        query: String,
        truncated: bool,
        result: Result<Vec<FileEntry>, String>,
    },
    PropsDone {
        path: String,
        result: Result<PropertiesData, String>,
    },
    BigFilesDone {
        req_id: u64,
        files: Vec<BigFileEntry>,
        scanned: usize,
        complete: bool,
    },
    OpProgressUpdate {
        op_id: u64,
        title: String,
        pct: u8,
        detail: String,
        speed_val: f64,
        speed_is_items: bool,
    },
    OpFinished {
        op_id: u64,
        ok_msg: Option<String>,
        errors: Vec<String>,
        clear_clip: bool,
        reload_dir: bool,
    },
    RepairLogLine(String),
    RepairFinished,
    TextLoaded {
        path: String,
        result: Result<(String, bool), String>,
    },
    Toast {
        message: String,
        is_error: bool,
    },
    ShowWindow {
        path: Option<String>,
    },
    ShellMenuDone(crate::shell_menu::ShellMenuOutcome),
}

pub fn base_name(p: &str) -> String {
    let trimmed = p.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return p.to_string();
    }
    if let Some(pos) = trimmed.rfind(['\\', '/']) {
        let name = &trimmed[pos + 1..];
        if !name.is_empty() {
            return name.to_string();
        }
    }
    trimmed.to_string()
}

pub fn parent_of(p: &str) -> String {
    let m = p.trim_end_matches(['\\', '/']);
    if m.len() == 2 && m.as_bytes()[1] == b':' {
        return "Home".to_string();
    }
    if m.is_empty() || m == "/" {
        return "Home".to_string();
    }
    match m.rfind(['\\', '/']) {
        None => "Home".to_string(),
        Some(0) => "/".to_string(),
        Some(i) => {
            let par = &m[..i];
            if par.len() == 2 && par.as_bytes()[1] == b':' {
                format!("{}\\", par)
            } else {
                par.to_string()
            }
        }
    }
}

pub fn fmt_size(b: u64) -> String {
    if b < 1024 {
        return format!("{} B", b);
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut val = b as f64;
    let mut idx = 0usize;
    loop {
        val /= 1024.0;
        if val < 1024.0 || idx >= 3 {
            break;
        }
        idx += 1;
    }
    if val < 10.0 {
        format!("{:.2} {}", val, UNITS[idx])
    } else {
        format!("{:.1} {}", val, UNITS[idx])
    }
}

pub fn fmt_date(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    use chrono::{DateTime, Local};
    if let Some(dt) = DateTime::from_timestamp_millis(ms) {
        let local: DateTime<Local> = dt.into();
        local.format("%Y-%m-%d %H:%M").to_string()
    } else {
        String::new()
    }
}
