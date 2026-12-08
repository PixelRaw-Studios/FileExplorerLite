use crate::models::{
    base_name, fmt_date, parent_of, BigFileEntry, DriveInfo, FileEntry, PropertiesData,
    SpecialFolders,
};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SKIP_DIRS: &[&str] = &[
    "$recycle.bin",
    "system volume information",
    "recycler",
    "$winreagent",
];

pub const TEXT_VIEWER_EXTS: &[&str] = &[
    "txt",
    "log",
    "md",
    "json",
    "csv",
    "xml",
    "ini",
    "cfg",
    "bat",
    "cmd",
    "js",
    "ts",
    "css",
    "html",
    "htm",
    "py",
    "rs",
    "toml",
    "c",
    "cpp",
    "h",
    "hpp",
    "cs",
    "java",
    "sql",
    "yml",
    "yaml",
    "inf",
    "reg",
    "sh",
    "ps1",
    "gitignore",
];

/// Only text/code files open in the built-in Text Viewer.
/// Images, videos, audio, and PDFs are intentionally NOT handled in-app and open with the OS default program.
pub fn is_text_viewer_ext(ext: &str) -> bool {
    TEXT_VIEWER_EXTS.contains(&ext)
}

pub fn get_total_mem_bytes() -> u64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        unsafe {
            let mut st: MEMORYSTATUSEX = std::mem::zeroed();
            st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut st) != 0 {
                return st.ullTotalPhys;
            }
        }
        0
    }
    #[cfg(not(windows))]
    {
        if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    if let Some(kb) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        return kb * 1024;
                    }
                }
            }
        }
        0
    }
}

pub fn is_admin() -> bool {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        const TOKEN_QUERY: u32 = 0x0008;
        const TOKEN_ELEVATION_CLASS: u32 = 20;
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn OpenProcessToken(process: isize, desired_access: u32, token: *mut isize) -> i32;
            fn GetTokenInformation(
                token: isize,
                info_class: u32,
                info: *mut c_void,
                len: u32,
                ret_len: *mut u32,
            ) -> i32;
            fn CloseHandle(h: isize) -> i32;
        }
        unsafe {
            let mut token: isize = 0;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 || token == 0 {
                return false;
            }
            let mut elevated: u32 = 0;
            let mut ret_len: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TOKEN_ELEVATION_CLASS,
                &mut elevated as *mut u32 as *mut c_void,
                std::mem::size_of::<u32>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elevated != 0
        }
    }
    #[cfg(not(windows))]
    {
        std::env::var("USER").map(|u| u == "root").unwrap_or(false)
    }
}

pub fn special_folders() -> SpecialFolders {
    let home = dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string());
    let desktop = dirs::desktop_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            Path::new(&home)
                .join("Desktop")
                .to_string_lossy()
                .to_string()
        });
    let downloads = dirs::download_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            Path::new(&home)
                .join("Downloads")
                .to_string_lossy()
                .to_string()
        });
    let documents = dirs::document_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            Path::new(&home)
                .join("Documents")
                .to_string_lossy()
                .to_string()
        });
    let pictures = dirs::picture_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            Path::new(&home)
                .join("Pictures")
                .to_string_lossy()
                .to_string()
        });
    let music = dirs::audio_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| Path::new(&home).join("Music").to_string_lossy().to_string());
    let videos = dirs::video_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            Path::new(&home)
                .join("Videos")
                .to_string_lossy()
                .to_string()
        });

    #[cfg(windows)]
    let (sys_drive, recycle_path) = {
        let sd = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        let rp = format!("{}\\$Recycle.Bin", sd);
        (sd, rp)
    };
    #[cfg(not(windows))]
    let (sys_drive, recycle_path) = {
        let rp = Path::new(&home)
            .join(".local/share/Trash/files")
            .to_string_lossy()
            .to_string();
        ("/".to_string(), rp)
    };

    SpecialFolders {
        home,
        desktop,
        downloads,
        documents,
        pictures,
        music,
        videos,
        sys_drive,
        recycle_path,
    }
}

pub fn probe_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        };
        let mut out = Vec::new();
        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26u32 {
            if (mask & (1 << i)) == 0 {
                continue;
            }
            let ch = (b'A' + i as u8) as char;
            let letter = format!("{}:", ch);
            let mounted = format!("{}:\\", ch);
            let wide: Vec<u16> = OsStr::new(&mounted)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
            if dtype <= 1 {
                continue;
            }
            let default_lbl = match dtype {
                2 => "Removable Disk",
                3 => "Local Disk",
                4 => "Network Drive",
                5 => "CD/DVD Drive",
                _ => "Drive",
            };

            let mut vol_buf = [0u16; 260];
            let ok_vol = unsafe {
                GetVolumeInformationW(
                    wide.as_ptr(),
                    vol_buf.as_mut_ptr(),
                    vol_buf.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            };
            let label = if ok_vol != 0 {
                let len = vol_buf.iter().position(|&c| c == 0).unwrap_or(0);
                let s = String::from_utf16_lossy(&vol_buf[..len]).trim().to_string();
                if s.is_empty() {
                    default_lbl.to_string()
                } else {
                    s
                }
            } else {
                default_lbl.to_string()
            };

            let mut free_avail: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free: u64 = 0;
            let _ = unsafe {
                GetDiskFreeSpaceExW(
                    wide.as_ptr(),
                    &mut free_avail,
                    &mut total_bytes,
                    &mut total_free,
                )
            };

            out.push(DriveInfo {
                letter,
                mounted,
                label,
                total: total_bytes,
                free: free_avail,
                drive_type: dtype,
            });
        }
        out
    }

    #[cfg(not(windows))]
    {
        let mut drives = Vec::new();
        let (total, free) = unix_disk_space("/");
        drives.push(DriveInfo {
            letter: "/".to_string(),
            mounted: "/".to_string(),
            label: "Root Filesystem".to_string(),
            total,
            free,
            drive_type: 3,
        });
        if let Some(home) = dirs::home_dir() {
            let hs = home.to_string_lossy().to_string();
            let (ht, hf) = unix_disk_space(&hs);
            drives.push(DriveInfo {
                letter: "~".to_string(),
                mounted: hs,
                label: "Home".to_string(),
                total: ht,
                free: hf,
                drive_type: 3,
            });
        }
        drives
    }
}

#[cfg(not(windows))]
fn unix_disk_space(path: &str) -> (u64, u64) {
    if let Ok(out) = Command::new("df").args(["-B1", path]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        if let Some(line) = s.lines().nth(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let total = parts[1].parse::<u64>().unwrap_or(0);
                let avail = parts[3].parse::<u64>().unwrap_or(0);
                return (total, avail);
            }
        }
    }
    (0, 0)
}

pub fn norm_path(p: &str) -> String {
    let trimmed = p.trim().trim_matches('"');
    #[cfg(windows)]
    {
        if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
            return format!("{}\\", trimmed);
        }
    }
    trimmed.to_string()
}

pub fn is_recycle_path(p: &str) -> bool {
    let norm = p.trim().replace('/', "\\").to_ascii_lowercase();
    let bytes = norm.as_bytes();
    // Exact Windows Recycle Bin root: X:\$recycle.bin or X:\$recycle.bin\...
    if bytes.len() >= 15 && bytes[1] == b':' && bytes[2] == b'\\' {
        let rest = &norm[3..];
        if rest == "$recycle.bin" || rest.starts_with("$recycle.bin\\") {
            return true;
        }
    }
    // Exact XDG Trash path on Unix
    let unix_norm = p.trim().replace('\\', "/").to_ascii_lowercase();
    if let Some(idx) = unix_norm.find("/.local/share/trash") {
        let after = &unix_norm[idx + "/.local/share/trash".len()..];
        if after.is_empty() || after.starts_with('/') {
            return true;
        }
    }
    false
}

pub fn valid_name(n: &str) -> bool {
    let n = n.trim();
    if n.is_empty() || n == "." || n == ".." {
        return false;
    }
    if n.chars().any(|c| {
        matches!(
            c,
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        )
    }) {
        return false;
    }
    if n.ends_with('.') || n.ends_with(' ') {
        return false;
    }
    let stem = n.split('.').next().unwrap_or("").to_ascii_lowercase();
    !matches!(
        stem.as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

fn sys_time_ms(t: Result<SystemTime, std::io::Error>) -> i64 {
    t.ok()
        .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn list_dir(dir: &str) -> Result<Vec<FileEntry>, String> {
    let p = norm_path(dir);
    let rd = fs::read_dir(&p).map_err(|e| format!("Cannot open {}: {}", p, e))?;
    let mut entries = Vec::new();
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        let full = item.path().to_string_lossy().to_string();
        let meta = item.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = if is_dir {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let mtime_ms = meta
            .as_ref()
            .map(|m| sys_time_ms(m.modified()))
            .unwrap_or(0);
        let ext = if is_dir {
            String::new()
        } else {
            Path::new(&name)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };

        #[allow(unused_mut)]
        let mut is_hidden = name.starts_with('.') || name.starts_with('$');
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if let Some(m) = &meta {
                let attrs = m.file_attributes();
                // FILE_ATTRIBUTE_HIDDEN (0x2) | FILE_ATTRIBUTE_SYSTEM (0x4)
                if (attrs & 0x6) != 0 {
                    is_hidden = true;
                }
            }
        }

        entries.push(FileEntry {
            name,
            path: full,
            is_dir,
            ext,
            size,
            mtime_ms,
            is_hidden,
            deleted: None,
            origin: None,
            where_dir: None,
        });
    }
    Ok(entries)
}

// ---------- Recycle Bin $I* binary parser with 30s cache ----------

struct RecycleCache {
    items: Vec<FileEntry>,
    at: Instant,
}

static RECYCLE_CACHE: OnceLock<Mutex<Option<RecycleCache>>> = OnceLock::new();

pub fn clear_recycle_cache() {
    if let Some(m) = RECYCLE_CACHE.get() {
        if let Ok(mut g) = m.lock() {
            *g = None;
        }
    }
}

pub fn list_recycle_bin(drives: &[DriveInfo], is_very_low_end: bool) -> Vec<FileEntry> {
    let cache = RECYCLE_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(g) = cache.lock() {
        if let Some(c) = g.as_ref() {
            if c.at.elapsed() < Duration::from_secs(30) {
                return c.items.clone();
            }
        }
    }

    #[cfg(windows)]
    let result = {
        let mut records: Vec<(PathBuf, PathBuf)> = Vec::new();
        for d in drives {
            if d.drive_type == 4 {
                continue; // skip network drives
            }
            let bin = PathBuf::from(&d.mounted).join("$Recycle.Bin");
            if let Ok(users) = fs::read_dir(&bin) {
                for u in users.flatten() {
                    if !u.path().is_dir() {
                        continue;
                    }
                    if let Ok(files) = fs::read_dir(u.path()) {
                        for f in files.flatten() {
                            let fname = f.file_name().to_string_lossy().to_string();
                            if fname.len() > 2 && fname[..2].eq_ignore_ascii_case("$I") {
                                let r_name = format!("$R{}", &fname[2..]);
                                let r_path = u.path().join(r_name);
                                if fs::symlink_metadata(&r_path).is_ok() {
                                    records.push((f.path(), r_path));
                                }
                            }
                        }
                    }
                }
            }
        }
        let max_records = if is_very_low_end { 300 } else { 1000 };
        records.truncate(max_records);

        let mut out = Vec::new();
        for (info_path, item_path) in records {
            if let Ok(bytes) = fs::read(&info_path) {
                if let Some(entry) = parse_recycle_i_file(&bytes, &item_path) {
                    out.push(entry);
                }
            }
        }
        out
    };

    #[cfg(not(windows))]
    let result = {
        let _ = (drives, is_very_low_end);
        let trash = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join(".local/share/Trash/files");
        list_dir(&trash.to_string_lossy()).unwrap_or_default()
    };

    if let Ok(mut g) = cache.lock() {
        *g = Some(RecycleCache {
            items: result.clone(),
            at: Instant::now(),
        });
    }
    result
}

/// Pure-Rust Windows `$I*` Recycle Bin metadata parser (supports both Win7 v1 and Win10/11 v2 headers).
#[cfg(any(windows, test))]
pub fn parse_recycle_i_file(b: &[u8], item_path: &Path) -> Option<FileEntry> {
    if b.len() < 26 {
        return None;
    }
    let version = u32::from_le_bytes(b[0..4].try_into().ok()?);
    let size = u64::from_le_bytes(b[8..16].try_into().ok()?);
    let filetime = u64::from_le_bytes(b[16..24].try_into().ok()?);

    let utf16_slice: &[u8] = if version == 1 {
        &b[24..]
    } else if version == 2 && b.len() >= 28 {
        let chars = u32::from_le_bytes(b[24..28].try_into().ok()?) as usize;
        let byte_len = chars.saturating_mul(2).min(b.len() - 28);
        &b[28..28 + byte_len]
    } else {
        return None;
    };

    let u16s: Vec<u16> = utf16_slice
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&w| w != 0)
        .collect();
    let original = String::from_utf16_lossy(&u16s);
    if original.is_empty() {
        return None;
    }

    let deleted_ms = if filetime > 116_444_736_000_000_000 {
        ((filetime - 116_444_736_000_000_000) / 10_000) as i64
    } else {
        0
    };
    let deleted = if deleted_ms > 0 {
        fmt_date(deleted_ms)
    } else {
        String::new()
    };

    let is_dir = original.ends_with('\\') || original.ends_with('/') || item_path.is_dir();
    let name = base_name(&original);
    let ext = if is_dir {
        String::new()
    } else {
        Path::new(&name)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };

    Some(FileEntry {
        name,
        path: item_path.to_string_lossy().to_string(),
        is_dir,
        ext,
        size,
        mtime_ms: deleted_ms,
        is_hidden: false,
        deleted: Some(deleted),
        origin: Some(parent_of(&original)),
        where_dir: None,
    })
}

pub fn restore_recycle_items(paths: &[String]) -> Vec<String> {
    clear_recycle_cache();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let joined = paths.join("|");
        let script = r#"try{[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false}catch{};$sh=New-Object -ComObject Shell.Application;$bin=$sh.Namespace(10);$want=$env:FX_PATHS -split "\|";foreach($i in $bin.Items()){if($want -contains $i.Path){try{$i.InvokeVerb("undelete")}catch{foreach($v in $i.Verbs()){if($v.Name -match "estore|ndelete|ndo"){$v.DoIt();break}}}}}"#;
        let _ = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .env("FX_PATHS", joined)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let mut errs = Vec::new();
        for p in paths {
            if Path::new(p).exists() {
                errs.push(format!("{}: could not be restored", base_name(p)));
            }
        }
        errs
    }
    #[cfg(not(windows))]
    {
        let _ = paths;
        vec!["Recycle Bin restore is supported on Windows".to_string()]
    }
}

pub fn empty_recycle_bin() -> Result<(), String> {
    clear_recycle_cache();
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::{
            SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
        };
        let hr = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        if hr == 0 {
            Ok(())
        } else {
            Err(format!("Failed to empty Recycle Bin (0x{:08x})", hr as u32))
        }
    }
    #[cfg(not(windows))]
    {
        let trash = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join(".local/share/Trash/files");
        if trash.exists() {
            for e in fs::read_dir(&trash).map_err(|e| e.to_string())?.flatten() {
                let _ = if e.path().is_dir() {
                    fs::remove_dir_all(e.path())
                } else {
                    fs::remove_file(e.path())
                };
            }
        }
        Ok(())
    }
}

// ---------- Text Viewer reader (1 MB cap, UTF-8 + UTF-16LE BOM) ----------

pub fn read_text_file(path: &str) -> Result<(String, bool), String> {
    const MAX: usize = 1024 * 1024;
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let total = meta.len() as usize;
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let cap = total.min(MAX);
    let mut buf = vec![0u8; cap];
    let mut read_len = 0usize;
    while read_len < cap {
        let n = f.read(&mut buf[read_len..]).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        read_len += n;
    }
    buf.truncate(read_len);

    let text = if buf.len() >= 2 && buf[0] == 0xFF && buf[1] == 0xFE {
        let u16s: Vec<u16> = buf[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&buf).into_owned()
    };
    Ok((text, total > MAX))
}

// ---------- OS Shell Actions ----------

pub fn open_default(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let file: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            Err(format!("Could not open {}", base_name(path)))
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

pub fn open_with(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("rundll32.exe")
            .args(["shell32.dll,OpenAs_RunDLL", path])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        open_default(path)
    }
}

pub fn reveal_in_explorer(path: &str, select: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("explorer.exe");
        if select {
            cmd.arg(format!("/select,{}", path));
        } else {
            cmd.arg(path);
        }
        cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let target = if select {
            parent_of(path)
        } else {
            path.to_string()
        };
        open_default(&target)
    }
}

pub fn open_terminal(dir: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("cmd.exe")
            .args(["/c", "start", "cmd.exe"])
            .current_dir(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            if Command::new(term).current_dir(dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err("No terminal emulator found".to_string())
    }
}

// ---------- File Mutations (Create / Rename / Copy / Move / Delete) ----------

pub fn create_item(dir: &str, is_folder: bool, name: &str) -> Result<String, String> {
    if !valid_name(name) {
        return Err("Invalid name".to_string());
    }
    let dest = Path::new(dir).join(name.trim());
    if dest.exists() {
        return Err("An item with that name already exists".to_string());
    }
    if is_folder {
        fs::create_dir(&dest).map_err(|e| e.to_string())?;
    } else {
        fs::File::create(&dest).map_err(|e| e.to_string())?;
    }
    Ok(dest.to_string_lossy().to_string())
}

pub fn rename_item(old_path: &str, new_name: &str) -> Result<String, String> {
    if !valid_name(new_name) {
        return Err("Invalid name".to_string());
    }
    let old = Path::new(old_path);
    let par = old.parent().ok_or("No parent directory")?;
    let dest = par.join(new_name.trim());
    if dest.to_string_lossy().to_lowercase() != old_path.to_lowercase() && dest.exists() {
        return Err("An item with that name already exists".to_string());
    }
    fs::rename(old, &dest).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

fn unique_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let p = Path::new(name);
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    for i in 1..1000 {
        let cand = if i == 1 {
            format!("{} - Copy{}", stem, ext)
        } else {
            format!("{} - Copy ({}){}", stem, i, ext)
        };
        if !dir.join(&cand).exists() {
            return cand;
        }
    }
    format!("{} - Copy {}{}", stem, chrono::Utc::now().timestamp(), ext)
}

fn is_inside(child: &Path, parent: &Path) -> bool {
    let sep = std::path::MAIN_SEPARATOR;
    let other_sep = if sep == '\\' { '/' } else { '\\' };
    let c = child
        .to_string_lossy()
        .replace(other_sep, &sep.to_string())
        .to_lowercase();
    let mut p = parent
        .to_string_lossy()
        .replace(other_sep, &sep.to_string())
        .trim_end_matches(sep)
        .to_lowercase();
    if c.trim_end_matches(sep) == p {
        return true;
    }
    p.push(sep);
    c.starts_with(&p)
}

fn measure_tree(path: &Path) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut count = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if let Ok(meta) = fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if let Ok(rd) = fs::read_dir(&cur) {
                    for e in rd.flatten() {
                        stack.push(e.path());
                    }
                }
            } else {
                bytes += meta.len();
                count += 1;
            }
        }
    }
    (bytes, count)
}

fn copy_file_streaming(
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let mut r = fs::File::open(src).map_err(|e| e.to_string())?;
    let mut w = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 256 * 1024]; // 256 KB sequential buffer for HDDs
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(w);
            let _ = fs::remove_file(dest);
            return Err("Cancelled".to_string());
        }
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        on_bytes(n as u64);
    }
    Ok(())
}

fn copy_tree(
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        return Err(
            "Symbolic links and junctions cannot be copied or moved across drives automatically"
                .to_string(),
        );
    }
    if meta.is_dir() {
        fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".to_string());
            }
            copy_tree(&e.path(), &dest.join(e.file_name()), cancel, on_bytes)?;
        }
        Ok(())
    } else {
        copy_file_streaming(src, dest, cancel, on_bytes)
    }
}

pub fn copy_or_move<F>(
    sources: &[String],
    target_dir: &str,
    is_cut: bool,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Vec<String>
where
    F: FnMut(u8, String, f64, bool),
{
    let target = PathBuf::from(target_dir);
    let mut errors = Vec::new();
    let total_bytes: u64 = if !is_cut {
        on_progress(0, "Preparing...".to_string(), 0.0, false);
        sources.iter().map(|s| measure_tree(Path::new(s)).0).sum()
    } else {
        0
    };
    let mut done_bytes = 0u64;
    let mut win_bytes = 0u64;
    let mut last_tick = Instant::now();
    let mut ema_bps = 0.0_f64;
    let started_at = Instant::now();

    for (idx, src_str) in sources.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            errors.push("Cancelled".to_string());
            break;
        }
        let src = Path::new(src_str);
        let name = base_name(src_str);
        on_progress(
            if is_cut {
                ((idx * 100) / sources.len().max(1)) as u8
            } else {
                (done_bytes * 99)
                    .checked_div(total_bytes)
                    .map_or(0, |v| v.min(99) as u8)
            },
            name.clone(),
            ema_bps,
            false,
        );

        if !src.exists() {
            errors.push(format!("{}: Source no longer exists", name));
            continue;
        }
        if is_inside(&target, src) && src.parent() != Some(target.as_path()) {
            errors.push(format!("{}: Cannot copy a folder into itself", name));
            continue;
        }
        let same_dir = src
            .parent()
            .map(|p| p.to_string_lossy().eq_ignore_ascii_case(target_dir))
            .unwrap_or(false);
        if is_cut && same_dir {
            continue;
        }

        let dest_name = unique_name(&target, &name);
        let dest = target.join(&dest_name);

        let res = if is_cut {
            let item_bytes = fs::metadata(src)
                .map(|m| if m.is_file() { m.len() } else { 0 })
                .unwrap_or(0);
            match fs::rename(src, &dest) {
                Ok(()) => {
                    done_bytes += item_bytes;
                    let dt = started_at.elapsed().as_secs_f64().max(0.05);
                    if item_bytes > 0 {
                        ema_bps = done_bytes as f64 / dt;
                        on_progress(
                            (((idx + 1) * 99) / sources.len().max(1)) as u8,
                            name.clone(),
                            ema_bps,
                            false,
                        );
                    } else {
                        let ips = (idx + 1) as f64 / dt;
                        on_progress(
                            (((idx + 1) * 99) / sources.len().max(1)) as u8,
                            name.clone(),
                            ips,
                            true,
                        );
                    }
                    Ok(())
                }
                Err(_) => {
                    // Cross-volume fallback: copy + delete with live speed sampling
                    let (tb, _) = measure_tree(src);
                    let mut local_done = 0u64;
                    let r = copy_tree(src, &dest, &cancel, &mut |n| {
                        local_done += n;
                        win_bytes += n;
                        let dt = last_tick.elapsed().as_secs_f64();
                        if dt >= 0.12 {
                            let inst_bps = win_bytes as f64 / dt;
                            ema_bps = if ema_bps <= 1.0 {
                                inst_bps
                            } else {
                                ema_bps * 0.45 + inst_bps * 0.55
                            };
                            win_bytes = 0;
                            last_tick = Instant::now();
                            let pct = (local_done * 99)
                                .checked_div(tb)
                                .map_or(50, |v| v.min(99) as u8);
                            on_progress(pct, name.clone(), ema_bps, false);
                        }
                    });
                    if r.is_ok() {
                        if src.is_dir() {
                            let _ = fs::remove_dir_all(src);
                        } else {
                            let _ = fs::remove_file(src);
                        }
                    }
                    r
                }
            }
        } else {
            copy_tree(src, &dest, &cancel, &mut |n| {
                done_bytes += n;
                win_bytes += n;
                let dt = last_tick.elapsed().as_secs_f64();
                if dt >= 0.12 {
                    let inst_bps = win_bytes as f64 / dt;
                    ema_bps = if ema_bps <= 1.0 {
                        inst_bps
                    } else {
                        ema_bps * 0.45 + inst_bps * 0.55
                    };
                    win_bytes = 0;
                    last_tick = Instant::now();
                    let pct = (done_bytes * 99)
                        .checked_div(total_bytes)
                        .map_or(50, |v| v.min(99) as u8);
                    on_progress(pct, name.clone(), ema_bps, false);
                }
            })
        };

        if let Err(e) = res {
            errors.push(format!("{}: {}", name, e));
            if e == "Cancelled" {
                break;
            }
        }
    }
    errors
}

pub fn delete_items<F>(
    paths: &[String],
    permanent: bool,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Vec<String>
where
    F: FnMut(u8, String, f64, bool),
{
    let mut errors = Vec::new();
    for p in paths {
        let trimmed = p.trim_end_matches(['\\', '/']);
        if trimmed.is_empty() || (trimmed.len() == 2 && trimmed.as_bytes()[1] == b':') {
            return vec!["Refusing to delete a drive root".to_string()];
        }
    }

    let any_recycle = paths.iter().any(|p| is_recycle_path(p));
    let _permanent = permanent || any_recycle;

    #[cfg(windows)]
    if !_permanent {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::{
            SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FO_DELETE, SHFILEOPSTRUCTW,
        };
        on_progress(
            35,
            "Moving to Recycle Bin...".to_string(),
            paths.len() as f64,
            true,
        );
        let mut wide: Vec<u16> = Vec::new();
        for p in paths {
            wide.extend(OsStr::new(p).encode_wide());
            wide.push(0);
        }
        wide.push(0); // double null-terminated
        let mut op = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            wFunc: FO_DELETE,
            pFrom: wide.as_ptr(),
            pTo: std::ptr::null(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
            fAnyOperationsAborted: 0,
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: std::ptr::null(),
        };
        let code = unsafe { SHFileOperationW(&mut op) };
        clear_recycle_cache();
        if code != 0 {
            errors.push(format!("Recycle Bin operation failed (code {})", code));
        }
        return errors;
    }

    let total = paths.len().max(1);
    let del_start = Instant::now();
    let mut del_bytes = 0u64;
    let mut last_del_tick = Instant::now();
    for (idx, p_str) in paths.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            errors.push("Cancelled".to_string());
            break;
        }
        let name = base_name(p_str);
        if let Ok(m) = fs::symlink_metadata(p_str) {
            if m.is_file() {
                del_bytes += m.len();
            }
        }
        let dt_total = del_start.elapsed().as_secs_f64().max(0.05);
        if idx == 0 || last_del_tick.elapsed().as_millis() >= 100 || idx + 1 == total {
            last_del_tick = Instant::now();
            if del_bytes > 0 {
                on_progress(
                    ((idx * 100) / total) as u8,
                    name.clone(),
                    del_bytes as f64 / dt_total,
                    false,
                );
            } else {
                on_progress(
                    ((idx * 100) / total) as u8,
                    name.clone(),
                    (idx + 1) as f64 / dt_total,
                    true,
                );
            }
        }
        let p = Path::new(p_str);
        let in_recycle = is_recycle_path(p_str);

        let remove_entry = |target: &Path| -> std::io::Result<()> {
            clear_readonly_attr(target);
            match fs::symlink_metadata(target) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
                Ok(meta) => {
                    if meta.is_dir() && !meta.file_type().is_symlink() {
                        match fs::remove_dir_all(target) {
                            Ok(()) => Ok(()),
                            Err(_) => {
                                clear_readonly_tree(target);
                                fs::remove_dir_all(target)
                            }
                        }
                    } else {
                        match fs::remove_file(target) {
                            Ok(()) => Ok(()),
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                            Err(_) => fs::remove_dir(target),
                        }
                    }
                }
            }
        };

        let res = remove_entry(p);
        if let Err(e) = res {
            if !(in_recycle && e.kind() == std::io::ErrorKind::NotFound) {
                errors.push(format!("{}: {}", name, e));
            }
        }
        if in_recycle && name.len() > 2 && name[..2].eq_ignore_ascii_case("$R") {
            if let Some(par) = p.parent() {
                let info_p = par.join(format!("$I{}", &name[2..]));
                clear_readonly_attr(&info_p);
                let _ = fs::remove_file(&info_p);
            }
        }
    }
    clear_recycle_cache();
    errors
}

fn clear_readonly_attr(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_NORMAL};
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_NORMAL);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

fn clear_readonly_tree(root: &Path) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        clear_readonly_attr(&cur);
        if let Ok(rd) = fs::read_dir(&cur) {
            for e in rd.flatten() {
                let ep = e.path();
                if let Ok(m) = fs::symlink_metadata(&ep) {
                    if m.file_type().is_symlink() {
                        continue;
                    }
                    clear_readonly_attr(&ep);
                    if m.is_dir() {
                        stack.push(ep);
                    }
                }
            }
        }
    }
}

// ---------- Properties (15s cap recursive walk) ----------

pub fn compute_properties(path: &str) -> Result<PropertiesData, String> {
    let p = Path::new(path);
    let meta = fs::metadata(p).map_err(|e| e.to_string())?;
    let is_dir = meta.is_dir();
    let name = base_name(path);
    let ext = if is_dir {
        String::new()
    } else {
        p.extension()
            .map(|e| e.to_string_lossy().to_uppercase())
            .unwrap_or_default()
    };
    let type_label = if is_dir {
        "File folder".to_string()
    } else if !ext.is_empty() {
        format!("{} file", ext)
    } else {
        "File".to_string()
    };

    let mut size = 0u64;
    let mut disk = 0u64;
    let mut files = 0u64;
    let mut folders = 0u64;
    let mut partial = false;

    if is_dir {
        let t0 = Instant::now();
        let mut stack = vec![p.to_path_buf()];
        while let Some(cur) = stack.pop() {
            if t0.elapsed() > Duration::from_secs(15) {
                partial = true;
                break;
            }
            if let Ok(rd) = fs::read_dir(&cur) {
                for e in rd.flatten() {
                    if let Ok(m) = fs::symlink_metadata(e.path()) {
                        if m.file_type().is_symlink() {
                            continue;
                        }
                        if m.is_dir() {
                            folders += 1;
                            stack.push(e.path());
                        } else {
                            let len = m.len();
                            size += len;
                            disk += len.div_ceil(4096) * 4096;
                            files += 1;
                        }
                    }
                }
            }
        }
    } else {
        size = meta.len();
        disk = size.div_ceil(4096) * 4096;
        files = 1;
    }

    Ok(PropertiesData {
        name,
        path: path.to_string(),
        type_label,
        location: parent_of(path),
        size,
        size_on_disk: disk,
        files,
        folders,
        partial,
        created: fmt_date(sys_time_ms(meta.created())),
        modified: fmt_date(sys_time_ms(meta.modified())),
        is_dir,
        loading: false,
    })
}

// ---------- Search (BFS depth 6, 20s cap, 150/300 max) ----------

pub fn search_files(root: &str, query: &str, is_low_end: bool) -> (Vec<FileEntry>, bool) {
    let term = query.trim().to_lowercase();
    if term.is_empty() {
        return (Vec::new(), false);
    }
    let max_found = if is_low_end { 150 } else { 300 };
    let mut found = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((PathBuf::from(root), 0usize));
    let t0 = Instant::now();

    while let Some((dir, depth)) = queue.pop_front() {
        if found.len() >= max_found || t0.elapsed() > Duration::from_secs(20) {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let low = name.to_lowercase();
            let path = e.path();
            if low.contains(&term) {
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let size = if is_dir {
                    0
                } else {
                    meta.as_ref().map(|m| m.len()).unwrap_or(0)
                };
                let mtime_ms = meta
                    .as_ref()
                    .map(|m| sys_time_ms(m.modified()))
                    .unwrap_or(0);
                let ext = if is_dir {
                    String::new()
                } else {
                    path.extension()
                        .map(|x| x.to_string_lossy().to_lowercase())
                        .unwrap_or_default()
                };
                found.push(FileEntry {
                    name,
                    path: path.to_string_lossy().to_string(),
                    is_dir,
                    ext,
                    size,
                    mtime_ms,
                    is_hidden: false,
                    deleted: None,
                    origin: None,
                    where_dir: Some(dir.to_string_lossy().to_string()),
                });
                if found.len() >= max_found {
                    break;
                }
            }
            if depth < 6 && !SKIP_DIRS.contains(&low.as_str()) {
                if let Ok(ft) = e.file_type() {
                    if ft.is_dir() && !ft.is_symlink() {
                        queue.push_back((path, depth + 1));
                    }
                }
            }
        }
    }
    let truncated = found.len() >= max_found || t0.elapsed() >= Duration::from_secs(20);
    (found, truncated)
}

// ---------- Largest Files (top 50, 25s / 150k files cap) ----------

pub fn find_big_files(root: &str) -> (Vec<BigFileEntry>, usize, bool) {
    let mut top: Vec<BigFileEntry> = Vec::with_capacity(51);
    let mut queue = VecDeque::new();
    queue.push_back(PathBuf::from(root));
    let t0 = Instant::now();
    let mut scanned = 0usize;

    while let Some(dir) = queue.pop_front() {
        if scanned >= 150_000 || t0.elapsed() > Duration::from_secs(25) {
            return (top, scanned, false);
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            if let Ok(meta) = fs::symlink_metadata(&path) {
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    if !SKIP_DIRS.contains(&name.to_lowercase().as_str()) {
                        queue.push_back(path);
                    }
                } else {
                    scanned += 1;
                    let sz = meta.len();
                    let min_top = top.last().map(|x| x.size).unwrap_or(0);
                    if top.len() < 50 || sz > min_top {
                        top.push(BigFileEntry {
                            path: path.to_string_lossy().to_string(),
                            name,
                            size: sz,
                        });
                        top.sort_by_key(|b| std::cmp::Reverse(b.size));
                        top.truncate(50);
                    }
                }
            }
        }
    }
    (top, scanned, true)
}

// ---------- Windows Startup Registry & Elevation ----------

pub fn is_startup_enabled() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("reg.exe")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "FileExplorerLite",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout).contains("FileExplorerLite")
            })
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_startup_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let cmd = format!("\"{}\" --background", exe);
        let status = if enable {
            Command::new("reg.exe")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "FileExplorerLite",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &cmd,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
        } else {
            Command::new("reg.exe")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "FileExplorerLite",
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
        };
        match status {
            Ok(s) if s.success() => Ok(()),
            _ => Err("Could not update Windows startup registry".to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
        Err("Windows startup toggle is only available on Windows".to_string())
    }
}

pub fn elevate_self() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let op: Vec<u16> = OsStr::new("runas").encode_wide().chain(Some(0)).collect();
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            Err("Administrator request was cancelled or failed".to_string())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Err("Elevation is only available on Windows".to_string())
    }
}

/// Native Windows Save/Open JSON file dialog (zero external crate bloat, works on Windows 7 SP1).
#[cfg(windows)]
pub fn win_pick_json_file(save: bool, default_name: &str) -> Option<PathBuf> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT,
        OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    let mut buf = [0u16; 1024];
    for (i, u) in OsStr::new(default_name)
        .encode_wide()
        .take(1000)
        .enumerate()
    {
        buf[i] = u;
    }
    let filter: Vec<u16> = OsStr::new("JSON Profile (*.json)\0*.json\0All Files (*.*)\0*.*\0\0")
        .encode_wide()
        .collect();
    let def_ext: Vec<u16> = OsStr::new("json").encode_wide().chain(Some(0)).collect();
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = if save {
        OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST
    } else {
        OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if ok != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    } else {
        None
    }
}

#[cfg(windows)]
pub fn win_pick_image_file() -> Option<PathBuf> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    let mut buf = [0u16; 1024];
    let filter: Vec<u16> = OsStr::new(
        "Images (*.png;*.jpg;*.jpeg;*.bmp)\0*.png;*.jpg;*.jpeg;*.bmp\0All Files (*.*)\0*.*\0\0",
    )
    .encode_wide()
    .collect();
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    } else {
        None
    }
}

/// Apply genuine hardware-anti-aliased rounded corners + native DWM shadow on Windows 11
/// (adds WS_BORDER without WS_CAPTION + DwmExtendFrameIntoClientArea(1,1,1,1) so Windows 11 DWM
/// actually applies DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND on frameless windows!).
#[cfg(windows)]
pub fn apply_rounded_window_corners(last_size: &mut (i32, i32), maximized: bool) {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    static CACHED_HWND: AtomicIsize = AtomicIsize::new(0);
    static STYLE_INIT: AtomicBool = AtomicBool::new(false);

    const GWL_STYLE: i32 = -16;
    const WS_BORDER: isize = 0x0080_0000;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    #[repr(C)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct Margins {
        cx_left: i32,
        cx_right: i32,
        cy_top: i32,
        cy_bottom: i32,
    }

    extern "system" {
        fn GetClientRect(hwnd: isize, lp_rect: *mut WinRect) -> i32;
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, val: *const c_void, cb: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, p_mar_inset: *const Margins) -> i32;
    }

    let mut hwnd = CACHED_HWND.load(Ordering::Relaxed);
    if hwnd == 0 {
        hwnd = find_own_main_hwnd();
        if hwnd != 0 {
            CACHED_HWND.store(hwnd, Ordering::Relaxed);
        } else {
            return;
        }
    }

    // One-time setup: add WS_BORDER (no titlebar!) + 1px DWM frame extension so Win11 DWM rounds corners smoothly!
    if !STYLE_INIT.swap(true, Ordering::Relaxed) {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            if (style & WS_BORDER) == 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_BORDER);
                SetWindowPos(
                    hwnd,
                    0,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
            }
            let m = Margins {
                cx_left: 1,
                cx_right: 1,
                cy_top: 1,
                cy_bottom: 1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
        }
    }

    let mut rc = WinRect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut rc) } == 0 {
        return;
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let key = if maximized { (-1, -1) } else { (w, h) };
    if *last_size == key {
        return;
    }
    *last_size = key;

    // Windows 11 native hardware-anti-aliased rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
    let pref: u32 = if maximized { 1 } else { 2 };
    let _ = unsafe { DwmSetWindowAttribute(hwnd, 33, &pref as *const u32 as *const c_void, 4) };
}

#[cfg(not(windows))]
pub fn apply_rounded_window_corners(_last_size: &mut (i32, i32), _maximized: bool) {}

/// Open PowerShell at the given directory (Windows 7 SP1–11).
pub fn open_powershell(dir: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::process::Command;
        let escaped = dir.replace('\'', "''");
        Command::new("powershell.exe")
            .args([
                "-NoExit",
                "-Command",
                &format!("Set-Location -LiteralPath '{}'", escaped),
            ])
            .current_dir(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        open_terminal(dir)
    }
}

/// Extract a razor-sharp HD native Windows Explorer shell icon (64x64 premultiplied RGBA).
/// Uses SHIL_JUMBO (256x256 -> smooth 64x64 downscale) with SHIL_EXTRALARGE (48x48) fallback,
/// and dual-background DrawIconEx (black + white DIBs) to recover mathematically exact alpha
/// with ZERO black edge halos on every Win7–Win11 icon format!
#[cfg(windows)]
pub fn extract_shell_icon_rgba(path: &str, ext: &str) -> Option<(usize, usize, Vec<u8>)> {
    use std::ffi::c_void;

    const SHGFI_ICON: u32 = 0x0000_0100;
    const SHGFI_LARGEICON: u32 = 0x0000_0000;
    const SHGFI_SYSICONINDEX: u32 = 0x0000_4000;
    const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
    const SHIL_EXTRALARGE: i32 = 2; // 48x48
    const SHIL_JUMBO: i32 = 4; // 256x256
    const ILD_TRANSPARENT: u32 = 0x0000_0001;
    const DI_NORMAL: u32 = 0x0003;
    const DIB_RGB_COLORS: u32 = 0;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IIMAGELIST: Guid = Guid {
        data1: 0x46EB5926,
        data2: 0x582E,
        data3: 0x4017,
        data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
    };

    #[repr(C)]
    struct IImageListVtbl {
        query_interface: *const c_void,
        add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        _pad: [*const c_void; 7],
        get_icon: unsafe extern "system" fn(*mut c_void, i32, u32, *mut isize) -> i32,
    }

    #[repr(C)]
    struct ShFileInfoW {
        h_icon: isize,
        i_icon: i32,
        dw_attributes: u32,
        sz_display_name: [u16; 260],
        sz_type_name: [u16; 80],
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    extern "system" {
        fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut ShFileInfoW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
        fn SHGetImageList(i_image_list: i32, riid: *const Guid, ppv_obj: *mut *mut c_void) -> i32;
        fn DestroyIcon(h_icon: isize) -> i32;
        fn DrawIconEx(
            hdc: isize,
            x: i32,
            y: i32,
            h_icon: isize,
            cx: i32,
            cy: i32,
            step: u32,
            hbr: isize,
            flags: u32,
        ) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn DeleteDC(hdc: isize) -> i32;
        fn SelectObject(hdc: isize, h: isize) -> isize;
        fn DeleteObject(ho: isize) -> i32;
        fn CreateDIBSection(
            hdc: isize,
            pbmi: *const BitmapInfoHeader,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: isize,
            offset: u32,
        ) -> isize;
    }

    // Helper: render an HICON at (sz x sz) onto both black and white DIBs -> exact premultiplied RGBA!
    unsafe fn render_hicon_exact_premul(h_icon: isize, sz: usize) -> Option<Vec<u8>> {
        let screen_dc = GetDC(0);
        let mem_dc = CreateCompatibleDC(screen_dc);
        ReleaseDC(0, screen_dc);
        if mem_dc == 0 {
            return None;
        }
        let bmi = BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: sz as i32,
            bi_height: -(sz as i32), // top-down
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let hbm = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0);
        if hbm == 0 || bits_ptr.is_null() {
            DeleteDC(mem_dc);
            return None;
        }
        let old = SelectObject(mem_dc, hbm);
        let byte_len = sz * sz * 4;
        let slice = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, byte_len);

        // Pass 1: draw onto solid black (0, 0, 0)
        slice.fill(0);
        DrawIconEx(mem_dc, 0, 0, h_icon, sz as i32, sz as i32, 0, 0, DI_NORMAL);
        let on_black = slice.to_vec();

        // Pass 2: draw onto solid white (255, 255, 255)
        slice.fill(255);
        DrawIconEx(mem_dc, 0, 0, h_icon, sz as i32, sz as i32, 0, 0, DI_NORMAL);
        let on_white = slice.to_vec();

        SelectObject(mem_dc, old);
        DeleteObject(hbm);
        DeleteDC(mem_dc);

        // Recover exact alpha = 255 - (white - black) and exact premultiplied RGB = on_black!
        let mut out = vec![0u8; byte_len];
        for i in 0..(sz * sz) {
            let k = i * 4;
            let bb = on_black[k] as i32;
            let bg = on_black[k + 1] as i32;
            let br = on_black[k + 2] as i32;
            let wb = on_white[k] as i32;
            let wg = on_white[k + 1] as i32;
            let wr = on_white[k + 2] as i32;

            let a_b = (255 - (wb - bb)).clamp(0, 255);
            let a_g = (255 - (wg - bg)).clamp(0, 255);
            let a_r = (255 - (wr - br)).clamp(0, 255);
            let a = ((a_r + a_g + a_b + 1) / 3).clamp(0, 255) as u8;

            if a == 0 {
                out[k] = 0;
                out[k + 1] = 0;
                out[k + 2] = 0;
                out[k + 3] = 0;
            } else {
                // Clamp premul RGB <= alpha to guarantee valid premultiplied RGBA
                out[k] = (br as u8).min(a);
                out[k + 1] = (bg as u8).min(a);
                out[k + 2] = (bb as u8).min(a);
                out[k + 3] = a;
            }
        }
        Some(out)
    }

    // Find tight non-transparent bounding box of an RGBA buffer
    fn opaque_bounds(rgba: &[u8], sz: usize) -> Option<(usize, usize, usize, usize)> {
        let (mut x0, mut y0, mut x1, mut y1) = (sz, sz, 0usize, 0usize);
        for y in 0..sz {
            for x in 0..sz {
                if rgba[(y * sz + x) * 4 + 3] > 8 {
                    if x < x0 {
                        x0 = x;
                    }
                    if y < y0 {
                        y0 = y;
                    }
                    if x > x1 {
                        x1 = x;
                    }
                    if y > y1 {
                        y1 = y;
                    }
                }
            }
        }
        if x1 >= x0 && y1 >= y0 {
            Some((x0, y0, x1 - x0 + 1, y1 - y0 + 1))
        } else {
            None
        }
    }

    let ext_low = ext.to_ascii_lowercase();
    let per_file = matches!(
        ext_low.as_str(),
        "exe" | "lnk" | "ico" | "scr" | "cur" | "url"
    );
    let (query, use_attr) = if per_file && !path.is_empty() {
        (path.to_string(), 0u32)
    } else if !ext_low.is_empty() {
        (format!("file.{}", ext_low), SHGFI_USEFILEATTRIBUTES)
    } else {
        ("file".to_string(), SHGFI_USEFILEATTRIBUTES)
    };

    let wide: Vec<u16> = query.encode_utf16().chain(std::iter::once(0)).collect();
    let mut shfi: ShFileInfoW = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            FILE_ATTRIBUTE_NORMAL,
            &mut shfi,
            std::mem::size_of::<ShFileInfoW>() as u32,
            SHGFI_SYSICONINDEX | use_attr,
        )
    };

    let get_ilist_icon = |shil: i32, idx: i32| -> isize {
        let mut h_ic: isize = 0;
        let mut ilist: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { SHGetImageList(shil, &IID_IIMAGELIST, &mut ilist) };
        if hr == 0 && !ilist.is_null() {
            unsafe {
                let vtbl = *(ilist as *const *const IImageListVtbl);
                let _ = ((*vtbl).get_icon)(ilist, idx, ILD_TRANSPARENT, &mut h_ic);
                ((*vtbl).release)(ilist);
            }
        }
        h_ic
    };

    // 1. Try SHIL_JUMBO (256x256) first! If it's a true HD icon (bounds > 68px), smoothly downscale to 64x64 HD!
    if ok != 0 {
        let h_jumbo = get_ilist_icon(SHIL_JUMBO, shfi.i_icon);
        if h_jumbo != 0 {
            let rendered = unsafe { render_hicon_exact_premul(h_jumbo, 256) };
            unsafe {
                DestroyIcon(h_jumbo);
            }
            if let Some(rgba256) = rendered {
                if let Some((bx, by, bw, bh)) = opaque_bounds(&rgba256, 256) {
                    if bw > 72 || bh > 72 {
                        // True HD 256x256 icon -> silky CatmullRom downscale to 64x64!
                        if let Some(img) = image::RgbaImage::from_raw(256, 256, rgba256) {
                            let resized = image::imageops::resize(
                                &img,
                                64,
                                64,
                                image::imageops::FilterType::CatmullRom,
                            );
                            return Some((64, 64, resized.into_raw()));
                        }
                    } else if bx < 8 && by < 8 && bw >= 24 && bh >= 24 {
                        // Legacy icon placed in top-left of 256x256 jumbo slot (e.g. 48x48) -> crop cleanly!
                        let crop_sz = bw.max(bh).clamp(32, 64);
                        if let Some(img) = image::RgbaImage::from_raw(256, 256, rgba256) {
                            let sub = image::imageops::crop_imm(
                                &img,
                                0,
                                0,
                                crop_sz as u32,
                                crop_sz as u32,
                            )
                            .to_image();
                            let resized = image::imageops::resize(
                                &sub,
                                64,
                                64,
                                image::imageops::FilterType::CatmullRom,
                            );
                            return Some((64, 64, resized.into_raw()));
                        }
                    }
                }
            }
        }

        // 2. Crisp 48x48 SHIL_EXTRALARGE fallback
        let h_xl = get_ilist_icon(SHIL_EXTRALARGE, shfi.i_icon);
        if h_xl != 0 {
            let rendered = unsafe { render_hicon_exact_premul(h_xl, 48) };
            unsafe {
                DestroyIcon(h_xl);
            }
            if let Some(rgba48) = rendered {
                return Some((48, 48, rgba48));
            }
        }
    }

    // 3. Last-resort 32x32 SHGFI_LARGEICON
    let mut shfi2: ShFileInfoW = unsafe { std::mem::zeroed() };
    let ok2 = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            FILE_ATTRIBUTE_NORMAL,
            &mut shfi2,
            std::mem::size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | use_attr,
        )
    };
    if ok2 != 0 && shfi2.h_icon != 0 {
        let rendered = unsafe { render_hicon_exact_premul(shfi2.h_icon, 32) };
        unsafe {
            DestroyIcon(shfi2.h_icon);
        }
        if let Some(rgba32) = rendered {
            return Some((32, 32, rgba32));
        }
    }
    None
}

#[cfg(not(windows))]
pub fn extract_shell_icon_rgba(_path: &str, _ext: &str) -> Option<(usize, usize, Vec<u8>)> {
    None
}

/// Check whether File Explorer Lite is currently registered as the per-user default folder opener
/// (`HKCU\Software\Classes\Folder\shell\open\command`).
pub fn is_default_explorer() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if exe.is_empty() {
            return false;
        }
        Command::new("reg.exe")
            .args([
                "query",
                r"HKCU\Software\Classes\Folder\shell\open\command",
                "/ve",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout)
                        .to_lowercase()
                        .contains(&exe)
            })
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Safely set or revert File Explorer Lite as the per-user default file explorer (100% reversible;
/// never modifies Windows Taskbar/Desktop `explorer.exe`).
pub fn set_default_explorer(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let key = r"HKCU\Software\Classes\Folder\shell\open\command";
        if enable {
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string();
            let cmd = format!("\"{}\" \"%1\"", exe);
            let s1 = Command::new("reg.exe")
                .args(["add", key, "/ve", "/t", "REG_SZ", "/d", &cmd, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?;
            if !s1.success() {
                return Err("Could not update default folder handler in Registry".into());
            }
            let s2 = Command::new("reg.exe")
                .args([
                    "add",
                    key,
                    "/v",
                    "DelegateExecute",
                    "/t",
                    "REG_SZ",
                    "/d",
                    "",
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?;
            if !s2.success() {
                return Err("Could not clear DelegateExecute in Registry".into());
            }
            Ok(())
        } else {
            let _ = Command::new("reg.exe")
                .args(["delete", key, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
        Ok(())
    }
}

/// Unhide and bring the running File Explorer Lite window to the foreground (used by background server).
#[cfg(windows)]
fn find_own_main_hwnd() -> isize {
    struct Search {
        pid: u32,
        hwnd: isize,
    }
    extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: isize, buf: *mut u16, max_count: i32) -> i32;
    }
    unsafe extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
        let st = &mut *(lparam as *mut Search);
        let mut wpid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut wpid);
        if wpid == st.pid {
            let mut buf = [0u16; 64];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title == "File Explorer Lite" {
                    st.hwnd = hwnd;
                    return 0;
                }
            }
        }
        1
    }
    unsafe {
        let mut st = Search {
            pid: GetCurrentProcessId(),
            hwnd: 0,
        };
        EnumWindows(enum_cb, &mut st as *mut Search as isize);
        st.hwnd
    }
}

pub fn show_and_focus_own_window() {
    #[cfg(windows)]
    {
        const SW_RESTORE: i32 = 9;
        extern "system" {
            fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }
        let hwnd = find_own_main_hwnd();
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

/// Ask Windows to trim unused working-set RAM pages (Win7 SP1–Win11, kernel32.dll).
/// Keeps the headless background server at ~2–3 MB RAM and keeps the active GUI lean.
pub fn trim_working_set() {
    #[cfg(windows)]
    {
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn SetProcessWorkingSetSize(h_process: isize, min_ws: usize, max_ws: usize) -> i32;
        }
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

/// Result of inspecting a path that may be a Windows virtual shell CLSID (`::{GUID}` or `shell:...`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellTarget {
    /// Normal filesystem path or mapped built-in view ("Home", Recycle Bin, User Home).
    LocalPath(String),
    /// Windows-only virtual namespace (e.g. AppsFolder `::{4234D49B-...}`, Control Panel, Network)
    /// that cannot be enumerated with `fs::read_dir` and should be handed off to `explorer.exe`.
    DelegateToWindowsExplorer(String),
}

/// Map known Windows Shell CLSIDs (This PC, Quick Access, Home, Recycle Bin, User Profile)
/// to native File Explorer Lite views, and detect other virtual CLSIDs (`::{...}` / `shell:...`)
/// so they delegate cleanly to `explorer.exe` instead of failing with `os error 3`.
pub fn resolve_shell_clsid(raw: &str, folders: &SpecialFolders) -> ShellTarget {
    let trimmed = raw.trim().trim_matches('"');
    let low = trimmed.to_ascii_lowercase();
    let norm = low.strip_prefix("shell:").unwrap_or(&low);

    if norm.contains("{20d04fe0-3aea-1069-a2d8-08002b30309d}") // This PC / Computer
        || norm.contains("{679f85cb-0220-4080-b29b-5540cc05aab6}") // Quick Access
        || norm.contains("{f874310e-b6b7-47dc-bc84-b9e6b38f5903}")
    // Win11 Home
    {
        return ShellTarget::LocalPath("Home".to_string());
    }
    if norm.contains("{645ff040-5081-101b-9f08-00aa002f954e}") // Recycle Bin
        || norm == "recyclebinfolder"
    {
        return ShellTarget::LocalPath(folders.recycle_path.clone());
    }
    if norm.contains("{59031a47-3f72-44a7-89c5-5595fe6b30ee}") // User Profile
        || norm == "profile"
    {
        return ShellTarget::LocalPath(folders.home.clone());
    }

    if low.starts_with("::{") || low.starts_with("shell:") {
        let arg = if low.starts_with("::{") {
            format!("shell:{}", trimmed)
        } else {
            trimmed.to_string()
        };
        return ShellTarget::DelegateToWindowsExplorer(arg);
    }

    ShellTarget::LocalPath(trimmed.to_string())
}

/// Open a Windows virtual shell namespace (e.g. `shell:::{4234D49B-...}`) in Windows Explorer.
pub fn open_shell_virtual_folder(shell_uri: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(shell_uri)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = shell_uri;
        Err("Windows virtual shell folders are only supported on Windows".to_string())
    }
}

// ---------- Archivers (WinRAR / 7-Zip auto-detection & launch) ----------

#[derive(Clone, Debug, Default)]
pub struct ArchiverTools {
    pub winrar: Option<String>,
    pub seven_zip: Option<String>,
}

pub fn detect_archivers() -> &'static ArchiverTools {
    static CACHE: std::sync::OnceLock<ArchiverTools> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let mut tools = ArchiverTools::default();
        let roots = [
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string()),
            std::env::var("ProgramFiles(x86)")
                .unwrap_or_else(|_| r"C:\Program Files (x86)".to_string()),
            std::env::var("ProgramW6432").unwrap_or_default(),
        ];
        for r in &roots {
            if r.is_empty() {
                continue;
            }
            if tools.winrar.is_none() {
                let p = Path::new(r).join("WinRAR").join("WinRAR.exe");
                if p.exists() {
                    tools.winrar = Some(p.to_string_lossy().to_string());
                }
            }
            if tools.seven_zip.is_none() {
                let p = Path::new(r).join("7-Zip").join("7zG.exe");
                if p.exists() {
                    tools.seven_zip = Some(p.to_string_lossy().to_string());
                }
            }
        }
        tools
    })
}

pub fn is_archive_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "iso" | "cab" | "z"
    )
}

pub fn run_winrar_add(paths: &[String]) -> Result<(), String> {
    let exe = detect_archivers()
        .winrar
        .as_deref()
        .ok_or_else(|| "WinRAR is not installed".to_string())?;
    if paths.is_empty() {
        return Ok(());
    }
    let first = Path::new(&paths[0]);
    let parent = first.parent().unwrap_or_else(|| Path::new("."));
    let stem = if first.is_dir() {
        first.file_name().map(|s| s.to_string_lossy().to_string())
    } else {
        first.file_stem().map(|s| s.to_string_lossy().to_string())
    }
    .unwrap_or_else(|| "Archive".to_string());
    let archive_name = unique_name(parent, &format!("{}.rar", stem));
    let archive_path = parent.join(archive_name);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("a").arg("-ep1").arg(archive_path);
    for p in paths {
        cmd.arg(p);
    }
    cmd.current_dir(parent)
        .spawn()
        .map_err(|e| format!("Could not launch WinRAR: {}", e))?;
    Ok(())
}

pub fn run_winrar_extract_here(archive: &str) -> Result<(), String> {
    let exe = detect_archivers()
        .winrar
        .as_deref()
        .ok_or_else(|| "WinRAR is not installed".to_string())?;
    let p = Path::new(archive);
    let parent = p.parent().unwrap_or_else(|| Path::new("."));
    std::process::Command::new(exe)
        .arg("x")
        .arg(archive)
        .arg(format!(
            "{}\\",
            parent.to_string_lossy().trim_end_matches('\\')
        ))
        .current_dir(parent)
        .spawn()
        .map_err(|e| format!("Could not launch WinRAR: {}", e))?;
    Ok(())
}

pub fn run_7zip_add(paths: &[String]) -> Result<(), String> {
    let exe = detect_archivers()
        .seven_zip
        .as_deref()
        .ok_or_else(|| "7-Zip is not installed".to_string())?;
    if paths.is_empty() {
        return Ok(());
    }
    let first = Path::new(&paths[0]);
    let parent = first.parent().unwrap_or_else(|| Path::new("."));
    let stem = if first.is_dir() {
        first.file_name().map(|s| s.to_string_lossy().to_string())
    } else {
        first.file_stem().map(|s| s.to_string_lossy().to_string())
    }
    .unwrap_or_else(|| "Archive".to_string());
    let archive_name = unique_name(parent, &format!("{}.7z", stem));
    let archive_path = parent.join(archive_name);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("a").arg("-ad").arg(archive_path);
    for p in paths {
        cmd.arg(p);
    }
    cmd.current_dir(parent)
        .spawn()
        .map_err(|e| format!("Could not launch 7-Zip: {}", e))?;
    Ok(())
}

pub fn run_7zip_extract_here(archive: &str) -> Result<(), String> {
    let exe = detect_archivers()
        .seven_zip
        .as_deref()
        .ok_or_else(|| "7-Zip is not installed".to_string())?;
    let p = Path::new(archive);
    let parent = p.parent().unwrap_or_else(|| Path::new("."));
    std::process::Command::new(exe)
        .arg("x")
        .arg(archive)
        .arg(format!("-o{}", parent.to_string_lossy()))
        .current_dir(parent)
        .spawn()
        .map_err(|e| format!("Could not launch 7-Zip: {}", e))?;
    Ok(())
}
