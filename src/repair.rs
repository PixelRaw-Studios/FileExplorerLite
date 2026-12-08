use crate::fs_ops::is_admin;
use crate::models::BgEvent;
use crate::settings_io::{load_settings, settings_file};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn log(tx: &Sender<BgEvent>, msg: impl Into<String>) {
    let _ = tx.send(BgEvent::RepairLogLine(msg.into()));
}

fn validate_repair_target(p: &str) -> Result<String, String> {
    let trimmed = p.trim();
    if trimmed.is_empty() {
        return Err("No target selected".to_string());
    }
    let low = trimmed
        .to_lowercase()
        .trim_end_matches(['\\', '/'])
        .to_string();
    let sys = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".to_string())
        .to_lowercase();
    let win = std::env::var("windir")
        .unwrap_or_else(|_| "C:\\Windows".to_string())
        .to_lowercase();
    if cfg!(windows) {
        if low == sys {
            return Err(
                "Refusing to touch the whole system drive - choose a folder or a USB/other drive."
                    .to_string(),
            );
        }
        if low.starts_with(&win) || low.starts_with(&format!("{}\\program files", sys)) {
            return Err("Refusing to touch Windows / Program Files.".to_string());
        }
    }
    if !Path::new(trimmed).exists() {
        return Err("Target not found".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn run_repair_tasks(
    tasks: Vec<(String, String)>,
    cancel: Arc<AtomicBool>,
    tx: Sender<BgEvent>,
) {
    for (name, arg) in tasks {
        if cancel.load(Ordering::Relaxed) {
            log(&tx, "Cancelled.");
            break;
        }
        log(&tx, format!("=== {} ===", name));
        match name.as_str() {
            "settings" => task_settings(&tx),
            "temp" => task_temp(&tx, &cancel),
            "iconcache" => task_iconcache(&tx),
            "unhide" => task_unhide(&tx, &arg),
            "lnkscan" => task_lnkscan(&tx, &arg),
            "lnkclean" => task_lnkclean(&tx, &arg),
            "sfc" => task_sfc(&tx),
            "chkdsk" => task_chkdsk(&tx, &arg),
            other => log(&tx, format!("Unknown repair task: {}", other)),
        }
    }
    log(&tx, "=== Finished ===");
    let _ = tx.send(BgEvent::RepairFinished);
}

fn task_settings(tx: &Sender<BgEvent>) {
    log(tx, "Checking app settings...");
    let path = settings_file();
    if !path.exists() {
        log(tx, "No settings saved yet.");
        return;
    }
    match fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        Some(v) if v.is_object() => log(tx, "Settings OK."),
        _ => {
            let (_, _, repaired) = load_settings(false);
            if repaired {
                log(tx, "Settings were damaged and restored from backup.");
            } else {
                log(tx, "Settings reset to safe defaults.");
            }
        }
    }
}

fn task_temp(tx: &Sender<BgEvent>, cancel: &AtomicBool) {
    log(tx, "Cleaning temporary files older than 1 day...");
    let mut dirs: Vec<PathBuf> = Vec::new();
    for var in ["TEMP", "TMP"] {
        if let Ok(v) = std::env::var(var) {
            let p = PathBuf::from(v);
            if p.exists() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    if cfg!(windows) {
        let win = std::env::var("windir").unwrap_or_else(|_| "C:\\Windows".to_string());
        let wt = PathBuf::from(win).join("Temp");
        if wt.exists() && !dirs.contains(&wt) {
            dirs.push(wt);
        }
    } else if dirs.is_empty() {
        let tmp = PathBuf::from("/tmp");
        if tmp.exists() {
            dirs.push(tmp);
        }
    }

    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(86400))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut total_files = 0u64;
    let mut total_freed = 0u64;

    for d in dirs {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let (f, b) = clean_dir_older(&d, cutoff, cancel);
        total_files += f;
        total_freed += b;
        log(
            tx,
            format!(
                "  {}: {} files, {:.1} MB",
                d.display(),
                f,
                b as f64 / 1_048_576.0
            ),
        );
    }
    log(
        tx,
        format!(
            "Done: removed {} files, freed {:.1} MB.",
            total_files,
            total_freed as f64 / 1_048_576.0
        ),
    );
}

fn clean_dir_older(dir: &Path, cutoff: SystemTime, cancel: &AtomicBool) -> (u64, u64) {
    let mut files = 0u64;
    let mut freed = 0u64;
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0);
    };
    for e in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let p = e.path();
        if let Ok(meta) = fs::symlink_metadata(&p) {
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let (sf, sb) = clean_dir_older(&p, cutoff, cancel);
                files += sf;
                freed += sb;
                let _ = fs::remove_dir(&p); // only succeeds if empty
            } else if let Ok(modified) = meta.modified() {
                if modified <= cutoff {
                    let len = meta.len();
                    if fs::remove_file(&p).is_ok() {
                        files += 1;
                        freed += len;
                    }
                }
            }
        }
    }
    (files, freed)
}

fn task_iconcache(tx: &Sender<BgEvent>) {
    if !cfg!(windows) {
        log(tx, "Icon cache rebuild is Windows only.");
        return;
    }
    log(tx, "Rebuilding icon & thumbnail cache...");
    let _ = Command::new("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .output();
    std::thread::sleep(Duration::from_millis(800));
    let mut removed = 0usize;
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        let ic = Path::new(&la).join("IconCache.db");
        if fs::remove_file(&ic).is_ok() {
            removed += 1;
        }
        let ex = Path::new(&la)
            .join("Microsoft")
            .join("Windows")
            .join("Explorer");
        if let Ok(rd) = fs::read_dir(&ex) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if (n.starts_with("thumbcache") || n.starts_with("iconcache"))
                    && n.ends_with(".db")
                    && fs::remove_file(e.path()).is_ok()
                {
                    removed += 1;
                }
            }
        }
    }
    log(
        tx,
        format!("Removed {} cache files. Restarting Explorer...", removed),
    );
    if Command::new("explorer.exe").spawn().is_err() {
        log(
            tx,
            "Start Explorer manually (Ctrl+Shift+Esc > File > New task > explorer).",
        );
    }
}

fn task_unhide(tx: &Sender<BgEvent>, arg: &str) {
    if !cfg!(windows) {
        log(tx, "Unhide attributes is Windows only.");
        return;
    }
    let target = match validate_repair_target(arg) {
        Ok(t) => t,
        Err(e) => {
            log(tx, format!("FAILED: {}", e));
            return;
        }
    };
    let t_trim = target.trim_end_matches(['\\', '/']);
    if t_trim.len() == 2 && t_trim.as_bytes()[1] == b':' {
        let is_removable = crate::fs_ops::probe_drives()
            .into_iter()
            .any(|d| d.letter.eq_ignore_ascii_case(t_trim) && d.drive_type == 2);
        if !is_removable {
            log(tx, "FAILED: Refusing recursive unhide on a fixed drive root - select a specific subfolder or removable USB drive.");
            return;
        }
    }
    log(
        tx,
        format!("Restoring hidden/system attributes on {}...", target),
    );
    let pattern = format!("{}\\*", t_trim);
    let mut cmd = Command::new("attrib");
    cmd.args(["-h", "-s", &pattern, "/s", "/d"]);
    apply_no_window(&mut cmd);
    let out = cmd.output();
    // Re-hide Windows system folders if root of a drive
    let t_trim = target.trim_end_matches(['\\', '/']);
    if t_trim.len() == 2 && t_trim.as_bytes()[1] == b':' {
        for sys_name in ["$RECYCLE.BIN", "System Volume Information", "RECYCLER"] {
            let p = Path::new(&target).join(sys_name);
            if p.exists() {
                let _ = Command::new("attrib")
                    .args(["+h", "+s", &p.to_string_lossy()])
                    .output();
            }
        }
    }
    match out {
        Ok(o) if o.status.success() => log(tx, "Done."),
        _ => log(tx, "Finished with warnings."),
    }
}

fn find_suspicious_lnks(root: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !cfg!(windows) {
        return out;
    }
    let script = r#"try{[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false}catch{};$ws=New-Object -ComObject WScript.Shell;Get-ChildItem -LiteralPath $env:FX_ROOT -Force | Where-Object {$_.Extension -eq ".lnk"} | ForEach-Object {$s=$ws.CreateShortcut($_.FullName);Write-Output ($_.FullName+"`t"+$s.TargetPath+"`t"+$s.Arguments)}"#;
    if let Ok(res) = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("FX_ROOT", root)
        .output()
    {
        let stdout = String::from_utf8_lossy(&res.stdout);
        for line in stdout.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.is_empty() || cols[0].is_empty() {
                continue;
            }
            let target = cols.get(1).copied().unwrap_or("");
            let args = cols.get(2).copied().unwrap_or("");
            let combined = format!("{} {}", target, args).to_lowercase();
            let bad = [
                "wscript", "cscript", "mshta", ".vbs", ".vbe", ".jse", ".scr", ".pif", ".wsf",
            ]
            .iter()
            .any(|kw| combined.contains(kw))
                || ((combined.contains("cmd.exe") || combined.contains("powershell"))
                    && (combined.contains("/c")
                        || combined.contains("-enc")
                        || combined.contains("-w hidden")
                        || combined.contains("attrib")));
            if bad {
                out.push(cols[0].to_string());
            }
        }
    }
    out
}

fn task_lnkscan(tx: &Sender<BgEvent>, arg: &str) {
    if !cfg!(windows) {
        log(tx, "Shortcut scan is Windows only.");
        return;
    }
    let target = match validate_repair_target(arg) {
        Ok(t) => t,
        Err(e) => {
            log(tx, format!("FAILED: {}", e));
            return;
        }
    };
    log(tx, format!("Scanning {}...", target));
    let lnks = find_suspicious_lnks(&target);
    for l in &lnks {
        log(tx, format!("  suspicious: {}", l));
    }
    if Path::new(&target).join("autorun.inf").exists() {
        log(tx, "  autorun.inf present");
    }
    log(tx, format!("{} suspicious shortcut(s) found.", lnks.len()));
}

fn task_lnkclean(tx: &Sender<BgEvent>, arg: &str) {
    if !cfg!(windows) {
        log(tx, "Shortcut cleanup is Windows only.");
        return;
    }
    let target = match validate_repair_target(arg) {
        Ok(t) => t,
        Err(e) => {
            log(tx, format!("FAILED: {}", e));
            return;
        }
    };
    log(
        tx,
        format!("Removing virus-style shortcuts on {}...", target),
    );
    let mut removed = 0usize;
    let dummy_cancel = Arc::new(AtomicBool::new(false));
    for f in find_suspicious_lnks(&target) {
        let errs = crate::fs_ops::delete_items(
            std::slice::from_ref(&f),
            false,
            dummy_cancel.clone(),
            |_, _, _, _| {},
        );
        if errs.is_empty() {
            removed += 1;
            log(tx, format!("  moved to Recycle Bin: {}", f));
        } else {
            log(tx, format!("  could not remove {}: {}", f, errs.join(", ")));
        }
    }
    let ar = Path::new(&target).join("autorun.inf");
    if ar.exists() {
        let _ = Command::new("attrib")
            .args(["-h", "-s", "-r", &ar.to_string_lossy()])
            .output();
        if fs::remove_file(&ar).is_ok() {
            removed += 1;
            log(tx, "  deleted autorun.inf");
        }
    }
    log(tx, format!("Removed {} item(s).", removed));
}

fn task_sfc(tx: &Sender<BgEvent>) {
    if !cfg!(windows) {
        log(tx, "SFC is Windows only.");
        return;
    }
    if !is_admin() {
        log(tx, "Administrator rights required.");
        return;
    }
    log(tx, "Running sfc /scannow (this may take 10-30 minutes)...");
    match Command::new("sfc").arg("/scannow").output() {
        Ok(o) => log(
            tx,
            format!("sfc exit code {}.", o.status.code().unwrap_or(-1)),
        ),
        Err(e) => log(tx, format!("sfc failed: {}", e)),
    }
}

fn task_chkdsk(tx: &Sender<BgEvent>, arg: &str) {
    if !cfg!(windows) {
        log(tx, "Check Disk is Windows only.");
        return;
    }
    if !is_admin() {
        log(tx, "Administrator rights required.");
        return;
    }
    // arg format: "C:|scan" or "C:|fix"
    let parts: Vec<&str> = arg.split('|').collect();
    let drive = parts.first().copied().unwrap_or("").to_uppercase();
    let fix = parts.get(1).copied() == Some("fix");
    if drive.len() != 2 || !drive.ends_with(':') {
        log(tx, format!("Bad drive: {}", drive));
        return;
    }
    log(
        tx,
        format!(
            "Running Check Disk ({}) on {}...",
            if fix { "repair" } else { "scan" },
            drive
        ),
    );
    let mut cmd = Command::new("chkdsk");
    cmd.arg(&drive);
    if fix {
        cmd.arg("/f");
    }
    match cmd.output() {
        Ok(o) => log(
            tx,
            format!("chkdsk exit code {}.", o.status.code().unwrap_or(-1)),
        ),
        Err(e) => log(tx, format!("chkdsk failed: {}", e)),
    }
}
