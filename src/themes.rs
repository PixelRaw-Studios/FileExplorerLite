use crate::models::{CustomTheme, Settings};
use egui::Color32;

#[derive(Clone, Debug)]
pub struct BuiltinTheme {
    pub id: &'static str,
    pub label: &'static str,
    pub glass: bool,
    pub is_light: bool,
    pub is_neon: bool,
    pub is_liquid: bool,
    pub is_macos: bool,
    pub is_hacker: bool,
    pub default_pa: f32,
    pub radius: f32,
    pub bg: &'static str,
    pub side: &'static str,
    pub accent: &'static str,
    pub text: &'static str,
    pub text_muted: &'static str,
    pub folder: &'static str,
    pub icon_primary: &'static str,
    pub file_fill: &'static str,
    pub g1: &'static str,
    pub g2: &'static str,
    pub glow1: Option<(&'static str, f32, f32, f32)>, // (hex, cx, cy, alpha)
    pub glow2: Option<(&'static str, f32, f32, f32)>,
}

pub const BUILTIN_THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        id: "aesthetic",
        label: "Aesthetic",
        glass: true,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.62,
        radius: 14.0,
        bg: "#1a1138",
        side: "#20163f",
        accent: "#c4a1ff",
        text: "#f6f1ff",
        text_muted: "#bdb2de",
        folder: "#ffd6a5",
        icon_primary: "#d9c2ff",
        file_fill: "#f3ecff",
        g1: "#1b1038",
        g2: "#0f2a4a",
        glow1: Some(("#ff8cc8", 0.10, 0.06, 0.45)),
        glow2: Some(("#788cff", 0.92, 0.10, 0.48)),
    },
    BuiltinTheme {
        id: "aestheticlite",
        label: "Aesthetic Lite",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.80,
        radius: 14.0,
        bg: "#1a1138",
        side: "#20163f",
        accent: "#c4a1ff",
        text: "#f6f1ff",
        text_muted: "#bdb2de",
        folder: "#ffd6a5",
        icon_primary: "#d9c2ff",
        file_fill: "#f3ecff",
        g1: "#2c1d52",
        g2: "#153a5c",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "lite",
        label: "Graphite",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.86,
        radius: 12.0,
        bg: "#17181c",
        side: "#1d1e23",
        accent: "#5ab4ff",
        text: "#f2f3f5",
        text_muted: "#9aa0aa",
        folder: "#ffca28",
        icon_primary: "#7cc4ff",
        file_fill: "#e8eaed",
        g1: "#252d3f",
        g2: "#0d0f14",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "midnight",
        label: "Midnight",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#0b1020",
        side: "#0e1428",
        accent: "#4f8cff",
        text: "#e6ecff",
        text_muted: "#8a97bd",
        folder: "#ffd166",
        icon_primary: "#7aa7ff",
        file_fill: "#dbe4ff",
        g1: "#0b1020",
        g2: "#04060d",
        glow1: Some(("#4f8cff", 0.18, 0.0, 0.35)),
        glow2: Some(("#7850ff", 1.0, 1.0, 0.22)),
    },
    BuiltinTheme {
        id: "amoled",
        label: "AMOLED Black",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.92,
        radius: 12.0,
        bg: "#000000",
        side: "#050505",
        accent: "#2dd4bf",
        text: "#ffffff",
        text_muted: "#8b8b8b",
        folder: "#f5c542",
        icon_primary: "#5eead4",
        file_fill: "#ffffff",
        g1: "#000000",
        g2: "#000000",
        glow1: Some(("#2dd4bf", 0.50, 0.0, 0.14)),
        glow2: None,
    },
    BuiltinTheme {
        id: "ocean",
        label: "Ocean",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#0a1a24",
        side: "#0c2230",
        accent: "#22d3ee",
        text: "#e6f7fb",
        text_muted: "#8db6c2",
        folder: "#ffd166",
        icon_primary: "#5eead4",
        file_fill: "#d4f3f9",
        g1: "#0c3a4a",
        g2: "#041016",
        glow1: Some(("#22d3ee", 0.10, 0.0, 0.28)),
        glow2: None,
    },
    BuiltinTheme {
        id: "forest",
        label: "Forest",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#101a14",
        side: "#0d150f",
        accent: "#4ade80",
        text: "#e8f5ec",
        text_muted: "#8fb09b",
        folder: "#e9c46a",
        icon_primary: "#86efac",
        file_fill: "#d9f2e1",
        g1: "#10301f",
        g2: "#06100a",
        glow1: Some(("#4ade80", 0.0, 0.0, 0.26)),
        glow2: None,
    },
    BuiltinTheme {
        id: "nord",
        label: "Nord",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.86,
        radius: 12.0,
        bg: "#2e3440",
        side: "#292e39",
        accent: "#88c0d0",
        text: "#eceff4",
        text_muted: "#a3adbf",
        folder: "#ebcb8b",
        icon_primary: "#88c0d0",
        file_fill: "#d8dee9",
        g1: "#40516d",
        g2: "#1d242f",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "dracula",
        label: "Dracula",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#282a36",
        side: "#21222c",
        accent: "#bd93f9",
        text: "#f8f8f2",
        text_muted: "#a9acc6",
        folder: "#f1fa8c",
        icon_primary: "#ff79c6",
        file_fill: "#f8f8f2",
        g1: "#1c1d27",
        g2: "#1c1d27",
        glow1: Some(("#ff79c6", 0.88, 0.0, 0.30)),
        glow2: Some(("#bd93f9", 0.0, 1.0, 0.30)),
    },
    BuiltinTheme {
        id: "rosepine",
        label: "Rose Pine",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#191724",
        side: "#14121f",
        accent: "#eb6f92",
        text: "#e0def4",
        text_muted: "#908caa",
        folder: "#f6c177",
        icon_primary: "#c4a7e7",
        file_fill: "#e0def4",
        g1: "#2a2342",
        g2: "#110e1d",
        glow1: Some(("#eb6f92", 0.82, 0.0, 0.28)),
        glow2: None,
    },
    BuiltinTheme {
        id: "mocha",
        label: "Mocha",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.84,
        radius: 12.0,
        bg: "#1d1713",
        side: "#17120e",
        accent: "#e0a96d",
        text: "#f3e9dd",
        text_muted: "#b8a38c",
        folder: "#e0a96d",
        icon_primary: "#d4a373",
        file_fill: "#f1e3d0",
        g1: "#2c2018",
        g2: "#0f0a07",
        glow1: Some(("#e0a96d", 0.85, 0.0, 0.25)),
        glow2: None,
    },
    BuiltinTheme {
        id: "sunset",
        label: "Sunset",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.78,
        radius: 12.0,
        bg: "#1f1416",
        side: "#190f11",
        accent: "#ff8a4c",
        text: "#fff1ea",
        text_muted: "#c4a095",
        folder: "#ffc857",
        icon_primary: "#ff9f6b",
        file_fill: "#ffe3d6",
        g1: "#ff8a4c",
        g2: "#3b1747",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "hacker",
        label: "Terminal",
        glass: false,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: true,
        default_pa: 0.86,
        radius: 12.0,
        bg: "#050805",
        side: "#030503",
        accent: "#39ff14",
        text: "#b6ffb0",
        text_muted: "#5fae5a",
        folder: "#39ff14",
        icon_primary: "#39ff14",
        file_fill: "#9cff8f",
        g1: "#041404",
        g2: "#020402",
        glow1: Some(("#39ff14", 0.50, 0.0, 0.18)),
        glow2: None,
    },
    BuiltinTheme {
        id: "light",
        label: "Clean Light",
        glass: false,
        is_light: true,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.80,
        radius: 12.0,
        bg: "#f7f8fa",
        side: "#eceff3",
        accent: "#0b6bcb",
        text: "#1b1f24",
        text_muted: "#5b6573",
        folder: "#e6a700",
        icon_primary: "#0b6bcb",
        file_fill: "#5b6573",
        g1: "#dfeaff",
        g2: "#ffeede",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "paper",
        label: "Warm Paper",
        glass: false,
        is_light: true,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.80,
        radius: 12.0,
        bg: "#fbf7ef",
        side: "#f1eadb",
        accent: "#b45309",
        text: "#2b2418",
        text_muted: "#7a6c55",
        folder: "#d97706",
        icon_primary: "#b45309",
        file_fill: "#7a6c55",
        g1: "#f6ead0",
        g2: "#ecd9b8",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "sakura",
        label: "Sakura",
        glass: false,
        is_light: true,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.80,
        radius: 12.0,
        bg: "#fff5f8",
        side: "#fde7ee",
        accent: "#d6336c",
        text: "#3b1f2b",
        text_muted: "#8a5a6c",
        folder: "#f08cae",
        icon_primary: "#d6336c",
        file_fill: "#8a5a6c",
        g1: "#ffe4ec",
        g2: "#f5e1ff",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "dark",
        label: "Win11 Dark",
        glass: true,
        is_light: false,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.90,
        radius: 8.0,
        bg: "#191919",
        side: "#1c1c1c",
        accent: "#4cc2ff",
        text: "#ffffff",
        text_muted: "#a6a6a6",
        folder: "#f2c94c",
        icon_primary: "#60cdff",
        file_fill: "#e8eaed",
        g1: "#191919",
        g2: "#202020",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "win11-light",
        label: "Win11 Light",
        glass: true,
        is_light: true,
        is_neon: false,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.92,
        radius: 8.0,
        bg: "#ffffff",
        side: "#f3f3f3",
        accent: "#0067c0",
        text: "#1a1a1a",
        text_muted: "#5f6368",
        folder: "#f2c94c",
        icon_primary: "#0067c0",
        file_fill: "#5f6368",
        g1: "#eef4fb",
        g2: "#f8fafd",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "neon",
        label: "Neon",
        glass: true,
        is_light: false,
        is_neon: true,
        is_liquid: false,
        is_macos: false,
        is_hacker: false,
        default_pa: 0.85,
        radius: 10.0,
        bg: "#0a0a0e",
        side: "#050508",
        accent: "#00f3ff",
        text: "#e0ffff",
        text_muted: "#00a8b8",
        folder: "#ff007f",
        icon_primary: "#00f3ff",
        file_fill: "#e0ffff",
        g1: "#05050a",
        g2: "#0a0614",
        glow1: Some(("#00f3ff", 0.15, 0.0, 0.28)),
        glow2: Some(("#ff007f", 0.95, 1.0, 0.28)),
    },
    BuiltinTheme {
        id: "macos-liquid-light",
        label: "macOS Liquid Light",
        glass: true,
        is_light: true,
        is_neon: false,
        is_liquid: true,
        is_macos: true,
        is_hacker: false,
        default_pa: 0.82,
        radius: 16.0,
        bg: "#ffffff",
        side: "#f5f6f8",
        accent: "#007aff",
        text: "#1d1d1f",
        text_muted: "#6e6e73",
        folder: "#4bb8f7",
        icon_primary: "#2c2d30",
        file_fill: "#6e6e73",
        g1: "#ffffff",
        g2: "#f7f8fa",
        glow1: None,
        glow2: None,
    },
    BuiltinTheme {
        id: "macos-liquid-dark",
        label: "macOS Liquid Dark",
        glass: true,
        is_light: false,
        is_neon: false,
        is_liquid: true,
        is_macos: true,
        is_hacker: false,
        default_pa: 0.80,
        radius: 16.0,
        bg: "#1e1f23",
        side: "#25262b",
        accent: "#0a84ff",
        text: "#f5f5f7",
        text_muted: "#98989f",
        folder: "#4bb8f7",
        icon_primary: "#e2e4e9",
        file_fill: "#e5e5ea",
        g1: "#1c1d21",
        g2: "#16171b",
        glow1: None,
        glow2: None,
    },
];

pub const ICON_SETS: &[(&str, &str, &str, &str)] = &[
    ("auto", "Match theme", "", ""),
    ("fluid", "Windows Fluid", "#60cdff", "#ffca28"),
    ("classic", "Classic", "#3b82f6", "#f5c542"),
    ("accent", "Follow accent", "", ""),
    ("pastel", "Pastel", "#a5b4fc", "#fbcfe8"),
    ("warm", "Warm", "#ffb86b", "#ff8a65"),
    ("mint", "Mint", "#5eead4", "#86efac"),
    ("cyber", "Neon cyber", "#00e5ff", "#00ffcc"),
    ("minimal", "Minimal mono", "", ""),
    ("ink", "Ink", "#1f2937", "#475569"),
    ("ocean", "Ocean", "#38bdf8", "#0ea5e9"),
    ("lava", "Lava", "#fb7185", "#f97316"),
    ("gold", "Gold", "#fbbf24", "#f59e0b"),
    ("lavender", "Lavender", "#c4b5fd", "#a78bfa"),
    ("neonpink", "Neon pink", "#ff4ecd", "#ffe66d"),
    ("slate", "Slate", "#94a3b8", "#cbd5e1"),
    ("sakura", "Sakura", "#f9a8d4", "#fecdd3"),
    ("matrix", "Matrix green", "#22ff88", "#00cc66"),
    ("candy", "Candy", "#ff5fa2", "#5ee1ff"),
    ("earth", "Earth", "#8b6f47", "#6b8e4e"),
    ("custom", "My colours...", "", ""),
];

pub const HOME_STYLES: &[(&str, &str)] = &[
    ("classic", "Classic"),
    ("tile", "Color tiles"),
    ("squircle", "Squircle"),
    ("flat", "Flat circle"),
    ("glass", "Glass"),
    ("outline", "Outline"),
    ("ring", "Ring"),
    ("duo", "Soft duotone"),
    ("neon", "Neon glow"),
    ("sticker", "Sticker"),
    ("mono", "Mono"),
    ("gradient", "Gradient"),
    ("hex", "Hexagon"),
    ("pill", "Pill"),
    ("pastel", "Pastel"),
    ("retro", "Retro"),
    ("frost", "Frost"),
    ("stripe", "Stripes"),
    ("cut", "Cut corner"),
    ("badge", "Badge"),
];

pub const WW_KEYS: &[(&str, &str)] = &[
    ("folder", "Folder"),
    ("desktop", "Desktop"),
    ("recycle", "Recycle Bin"),
    ("drive", "Local Drive"),
    ("downloads", "Downloads"),
    ("documents", "Documents"),
    ("pictures", "Pictures"),
    ("music", "Music"),
    ("videos", "Videos"),
];

pub const FONT_NAMES: &[&str] = &[
    "Segoe UI",
    "Tahoma",
    "Calibri",
    "Verdana",
    "Arial",
    "Georgia (serif)",
    "Consolas (mono)",
];

pub fn home_kind_color(kind: &str) -> Color32 {
    let hex = match kind {
        "desktop" => "#14b8a6",
        "downloads" => "#3b82f6",
        "documents" => "#f59e0b",
        "pictures" => "#22c55e",
        "music" => "#ec4899",
        "videos" => "#8b5cf6",
        "recycle" => "#94a3b8",
        "folder" => "#fbbf24",
        "drive" => "#64748b",
        _ => "#3b82f6",
    };
    parse_hex(hex).unwrap_or(Color32::from_rgb(59, 130, 246))
}

pub fn default_ext_color(ext: &str) -> Option<Color32> {
    let hex = match ext {
        "pdf" => "#e01b1b",
        "doc" | "docx" | "rtf" | "odt" => "#2b579a",
        "ppt" | "pptx" => "#d24726",
        "xls" | "xlsx" | "ods" => "#217346",
        "csv" | "apk" | "torrent" => "#16a34a",
        "txt" => "#4a90e2",
        "md" => "#0f766e",
        "log" | "ini" | "cfg" => "#6b7280",
        "json" => "#7c6f1d",
        "xml" | "java" | "jar" => "#c2410c",
        "yml" | "yaml" => "#9a3412",
        "sql" => "#0e7490",
        "html" | "htm" => "#e34c26",
        "css" => "#2563eb",
        "js" => "#b59b00",
        "ts" => "#2f74c0",
        "py" => "#3776ab",
        "c" | "cpp" | "h" => "#1d4ed8",
        "rs" => "#ce422b",
        "cs" => "#7e22ce",
        "php" => "#6d28d9",
        "sh" => "#374151",
        "bat" | "cmd" | "inf" => "#4b5563",
        "ps1" => "#1e40af",
        "vbs" | "reg" => "#7f1d1d",
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" | "3gp" => "#7b1fa2",
        "srt" => "#9333ea",
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" | "mid" => "#e11d63",
        "zip" | "rar" | "7z" | "tar" | "gz" => "#b8860b",
        "iso" | "img" | "vhd" => "#8b5cf6",
        "exe" => "#607d8b",
        "msi" => "#00a3a3",
        "dll" | "sys" => "#64748b",
        "lnk" | "url" => "#0ea5e9",
        "psd" => "#1d6fd0",
        "ai" | "eps" => "#d97706",
        "fig" => "#a21caf",
        "ttf" | "otf" | "woff" => "#be185d",
        "epub" | "mobi" => "#0891b2",
        "db" | "sqlite" => "#475569",
        "bak" | "tmp" => "#78716c",
        _ => return None,
    };
    parse_hex(hex)
}

pub fn hash_ext_color(s: &str) -> Color32 {
    let mut h: u32 = 0;
    for b in s.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as u32);
    }
    let hue = (h % 360) as f32;
    hsl_to_rgb(hue, 0.52, 0.42)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ResolvedTheme {
    pub is_light: bool,
    pub is_glass: bool,
    pub is_neon: bool,
    pub is_liquid: bool,
    pub is_macos: bool,
    pub is_hacker: bool,
    pub perf_mode: bool,
    pub radius: f32,
    pub row_height: f32,
    pub font_size: f32,
    pub use_mono: bool,

    pub g1: Color32,
    pub g2: Color32,
    pub grad_angle: f32,
    pub glow1: Option<(Color32, f32, f32, f32)>,
    pub glow2: Option<(Color32, f32, f32, f32)>,

    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_content: Color32,
    pub bg_topbar: Color32,
    pub bg_tabs: Color32,
    pub bg_tab: Color32,
    pub bg_tab_active: Color32,
    pub bg_input: Color32,
    pub bg_tile: Color32,
    pub bg_tile_hover: Color32,
    pub bg_panel: Color32,
    pub bg_panel_head: Color32,
    pub bg_hover: Color32,
    pub bg_selected: Color32,
    pub bg_viewer: Color32,

    pub accent: Color32,
    pub on_accent: Color32,
    pub border: Color32,
    pub text_main: Color32,
    pub text_muted: Color32,
    pub folder_color: Color32,
    pub icon_primary: Color32,
    pub file_fill: Color32,
    pub track: Color32,
    pub neon_glow: f32,
    pub blur_opacity: f32,
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().strip_prefix('#')?;
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn lum(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8;
    let g = (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8;
    let bl = (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8;
    Color32::from_rgb(r, g, bl)
}

pub fn find_builtin(id: &str) -> &'static BuiltinTheme {
    let mapped = match id {
        "default" => "dark",
        "macos-light" => "macos-liquid-light",
        "macos-dark" | "macos-sonoma" | "macos-sequoia" | "macos-tahoe" | "macos-goldengate"
        | "liquid" => "macos-liquid-dark",
        other => other,
    };
    BUILTIN_THEMES
        .iter()
        .find(|t| t.id == mapped)
        .unwrap_or_else(|| BUILTIN_THEMES.last().unwrap()) // macos-liquid-dark default
}

pub fn resolve_theme(s: &Settings, preview_custom: Option<&CustomTheme>) -> ResolvedTheme {
    let custom = preview_custom.or_else(|| {
        s.theme
            .strip_prefix("custom:")
            .and_then(|name| s.custom_themes.iter().find(|c| c.name == name))
    });

    let mut rt = if let Some(c) = custom {
        let bg = parse_hex(&c.bg).unwrap_or(Color32::from_rgb(23, 24, 28));
        let side = parse_hex(&c.side).unwrap_or(Color32::from_rgb(29, 30, 35));
        let accent = parse_hex(&c.accent).unwrap_or(Color32::from_rgb(90, 180, 255));
        let text = parse_hex(&c.text).unwrap_or(Color32::from_rgb(242, 243, 245));
        let g1 = parse_hex(&c.g1).unwrap_or(bg);
        let g2 = parse_hex(&c.g2).unwrap_or(side);
        let is_light = lum(bg) > 0.6;
        let pa = if s.panel_auto { c.pa } else { s.panel_a }.clamp(0.3, 1.0);
        let panel = mix(bg, text, 0.09);
        let row_h = match c.dens.as_str() {
            "compact" => 24.0,
            "roomy" => 34.0,
            _ => 28.0,
        };
        ResolvedTheme {
            is_light,
            is_glass: s.blur_enabled && !s.perf,
            is_neon: false,
            is_liquid: false,
            is_macos: false,
            is_hacker: false,
            perf_mode: s.perf,
            radius: c.radius.clamp(0.0, 28.0),
            row_height: row_h,
            font_size: c.size.clamp(11.0, 16.0),
            use_mono: c.font == 6,
            g1,
            g2,
            grad_angle: c.ang,
            glow1: None,
            glow2: None,
            bg_window: with_alpha(bg, pa * 0.2),
            bg_sidebar: with_alpha(side, pa),
            bg_content: with_alpha(bg, pa),
            bg_topbar: with_alpha(side, pa),
            bg_tabs: if is_light {
                Color32::from_rgba_unmultiplied(255, 255, 255, 48)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 78)
            },
            bg_tab: with_alpha(text, 0.06),
            bg_tab_active: with_alpha(bg, pa),
            bg_input: with_alpha(text, 0.08),
            bg_tile: with_alpha(text, 0.06),
            bg_tile_hover: with_alpha(text, 0.13),
            bg_panel: panel,
            bg_panel_head: mix(bg, text, 0.05),
            bg_hover: with_alpha(text, 0.09),
            bg_selected: with_alpha(accent, 0.26),
            bg_viewer: if is_light {
                Color32::from_rgb(228, 231, 236)
            } else {
                mix(bg, Color32::BLACK, 0.5)
            },
            accent,
            on_accent: if lum(accent) > 0.55 {
                Color32::from_rgb(16, 19, 26)
            } else {
                Color32::WHITE
            },
            border: with_alpha(text, 0.16),
            text_main: text,
            text_muted: with_alpha(text, 0.65),
            folder_color: accent,
            icon_primary: accent,
            file_fill: text,
            track: with_alpha(text, 0.16),
            neon_glow: s.neon.clamp(0.2, 1.0),
            blur_opacity: if s.blur_enabled && !s.perf {
                s.blur_opacity.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    } else {
        let bt = find_builtin(&s.theme);
        let bg = parse_hex(bt.bg).unwrap_or(Color32::from_rgb(23, 24, 28));
        let side = parse_hex(bt.side).unwrap_or(Color32::from_rgb(29, 30, 35));
        let accent = parse_hex(bt.accent).unwrap_or(Color32::from_rgb(90, 180, 255));
        let text = parse_hex(bt.text).unwrap_or(Color32::WHITE);
        let text_muted = parse_hex(bt.text_muted).unwrap_or(Color32::GRAY);
        let g1 = parse_hex(bt.g1).unwrap_or(bg);
        let g2 = parse_hex(bt.g2).unwrap_or(side);
        let pa = if s.panel_auto {
            bt.default_pa
        } else {
            s.panel_a.clamp(0.12, 1.0)
        };
        let panel = mix(bg, text, if bt.is_light { 0.02 } else { 0.06 });
        let border = if bt.is_neon {
            with_alpha(accent, (s.neon * 0.55).clamp(0.2, 0.9))
        } else if bt.is_liquid {
            Color32::from_rgba_unmultiplied(255, 255, 255, 96)
        } else if bt.is_light {
            Color32::from_rgba_unmultiplied(0, 0, 0, 32)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        };

        ResolvedTheme {
            is_light: bt.is_light,
            is_glass: s.blur_enabled && !s.perf,
            is_neon: bt.is_neon,
            is_liquid: bt.is_liquid,
            is_macos: bt.is_macos,
            is_hacker: bt.is_hacker,
            perf_mode: s.perf,
            radius: bt.radius,
            row_height: 28.0,
            font_size: 13.0,
            use_mono: bt.is_hacker,
            g1,
            g2,
            grad_angle: 135.0,
            glow1: bt
                .glow1
                .and_then(|(h, x, y, a)| parse_hex(h).map(|c| (c, x, y, a))),
            glow2: bt
                .glow2
                .and_then(|(h, x, y, a)| parse_hex(h).map(|c| (c, x, y, a))),
            bg_window: with_alpha(bg, pa * 0.25),
            bg_sidebar: with_alpha(side, pa),
            bg_content: if bt.is_macos && bt.is_liquid {
                with_alpha(bg, (pa + if bt.is_light { 0.28 } else { 0.24 }).min(0.95))
            } else {
                with_alpha(bg, pa)
            },
            bg_topbar: with_alpha(side, pa),
            bg_tabs: with_alpha(mix(side, bg, 0.35), pa),
            bg_tab: if bt.is_light {
                Color32::from_rgba_unmultiplied(0, 0, 0, 16)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 16)
            },
            bg_tab_active: with_alpha(bg, (pa + 0.08).min(0.98)),
            bg_input: if bt.is_light {
                Color32::from_rgba_unmultiplied(255, 255, 255, 215)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 76)
            },
            bg_tile: if bt.is_light {
                Color32::from_rgba_unmultiplied(255, 255, 255, 195)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 7)
            },
            bg_tile_hover: if bt.is_light {
                Color32::from_rgba_unmultiplied(255, 255, 255, 240)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
            },
            bg_panel: panel,
            bg_panel_head: mix(panel, Color32::BLACK, 0.14),
            bg_hover: if bt.is_neon {
                Color32::from_rgba_unmultiplied(255, 0, 127, 42)
            } else if bt.is_light {
                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
            },
            bg_selected: if bt.is_macos {
                if bt.is_light {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 44)
                }
            } else {
                with_alpha(accent, if bt.is_light { 0.18 } else { 0.28 })
            },
            bg_viewer: if bt.is_light {
                Color32::from_rgb(232, 235, 240)
            } else {
                Color32::from_rgb(13, 14, 18)
            },
            accent,
            on_accent: if lum(accent) > 0.55 {
                Color32::from_rgb(12, 16, 24)
            } else {
                Color32::WHITE
            },
            border,
            text_main: text,
            text_muted,
            folder_color: parse_hex(bt.folder).unwrap_or(accent),
            icon_primary: parse_hex(bt.icon_primary).unwrap_or(accent),
            file_fill: parse_hex(bt.file_fill).unwrap_or(text),
            track: if bt.is_light {
                Color32::from_rgba_unmultiplied(0, 0, 0, 32)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 32)
            },
            neon_glow: s.neon.clamp(0.2, 1.0),
            blur_opacity: if s.blur_enabled && !s.perf {
                s.blur_opacity.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    };

    // Apply custom font color override
    if !s.font_auto {
        if let Some(fc) = parse_hex(&s.font_color) {
            rt.text_main = fc;
            rt.text_muted = with_alpha(fc, 0.70);
        }
    }

    // Apply Icon Color Set override
    match s.icon_theme.as_str() {
        "auto" => {}
        "accent" => {
            rt.icon_primary = rt.accent;
            rt.folder_color = rt.accent;
            rt.file_fill = rt.text_main;
        }
        "minimal" => {
            rt.icon_primary = rt.text_main;
            rt.folder_color = rt.text_main;
            rt.file_fill = with_alpha(rt.text_main, 0.75);
        }
        "custom" => {
            if let Some(p) = parse_hex(&s.icon_custom.primary) {
                rt.icon_primary = p;
                rt.file_fill = p;
            }
            if let Some(f) = parse_hex(&s.icon_custom.folder) {
                rt.folder_color = f;
            }
        }
        other => {
            if let Some((_, _, p_hex, f_hex)) = ICON_SETS.iter().find(|x| x.0 == other) {
                if let Some(p) = parse_hex(p_hex) {
                    rt.icon_primary = p;
                }
                if let Some(f) = parse_hex(f_hex) {
                    rt.folder_color = f;
                }
            }
        }
    }

    rt
}
