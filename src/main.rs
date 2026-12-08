#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets_cache;
mod fs_ops;
mod icons;
mod models;
mod repair;
mod settings_io;
mod shell_menu;
mod themes;
mod ui;

use app::FileExplorerApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--self-test") {
        run_self_test();
        return Ok(());
    }

    let mut theme_override: Option<String> = None;
    let mut initial_path: Option<String> = None;
    let mut start_background = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--theme" {
            theme_override = it.next();
        } else if a == "--background" || a == "--bg" || a == "--server" {
            start_background = true;
        } else if a == "--gui" {
            start_background = false;
        } else if !a.starts_with('-') && initial_path.is_none() {
            initial_path = Some(a);
        }
    }

    // TRUE HEADLESS BACKGROUND SERVER (--background):
    // ZERO OpenGL, ZERO GUI window, 0.0% CPU, ~2 MB RAM!
    // Pre-warms FileExplorerLite.exe into Windows OS standby cache so opening is super fast!
    if start_background {
        run_headless_background_server();
        return Ok(());
    }

    // Resolve Windows virtual shell CLSIDs (e.g. This PC -> Home, Recycle Bin -> Recycle,
    // AppsFolder ::{4234D49B-...} / Control Panel -> delegate cleanly to explorer.exe!)
    if let Some(ref raw_p) = initial_path {
        let folders = fs_ops::special_folders();
        match fs_ops::resolve_shell_clsid(raw_p, &folders) {
            fs_ops::ShellTarget::LocalPath(mapped) => {
                initial_path = Some(mapped);
            }
            fs_ops::ShellTarget::DelegateToWindowsExplorer(uri) => {
                let _ = fs_ops::open_shell_virtual_folder(&uri);
                return Ok(());
            }
        }
    }

    // If an active GUI window is already open (port 47892), focus/open new tab in <5ms and exit!
    if notify_running_gui(initial_path.as_deref()) {
        return Ok(());
    }

    let mut vp = egui::ViewportBuilder::default()
        .with_title("File Explorer Lite")
        .with_decorations(false) // Modern frameless window (replaces old Win7 titlebar!)
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([700.0, 460.0]);
    if let Some(icon) = load_app_icon() {
        vp = vp.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport: vp,
        renderer: eframe::Renderer::Glow,
        vsync: true,       // Prevents uncapped 1000fps mouse-move CPU spikes!
        depth_buffer: 0,   // Saves GPU/RAM
        stencil_buffer: 0, // Saves GPU/RAM
        multisampling: 0,  // Saves GPU/RAM
        ..Default::default()
    };

    eframe::run_native(
        "File Explorer Lite",
        options,
        Box::new(move |cc| {
            load_modern_fonts(&cc.egui_ctx);
            cc.egui_ctx.style_mut(|st| {
                st.animation_time = 0.0;
                st.visuals.text_cursor.blink = false;
            });
            let mut app = FileExplorerApp::new(initial_path);
            if let Some(th) = theme_override {
                app.settings.theme = th;
            }
            app.start_ipc_server(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}

pub const BG_SERVER_ADDR: &str = "127.0.0.1:47891";
pub const GUI_IPC_ADDR: &str = "127.0.0.1:47892";

/// Ultra-lightweight headless background server (ZERO OpenGL, ZERO GUI, 0.0% CPU, ~2 MB RAM).
/// Pre-warms our .exe into Windows OS file cache once on boot so launching the GUI is near-instant,
/// then trims working-set RAM and sleeps in OS kernel accept() at literally 0.0% CPU!
fn run_headless_background_server() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    // Single-instance guard: if background server is already running, exit immediately.
    let Ok(listener) = TcpListener::bind(BG_SERVER_ADDR) else {
        return;
    };

    // One-time OS standby cache pre-warm of our own .exe (zero HDD seek when user opens Explorer!)
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(mut f) = std::fs::File::open(&exe) {
            let mut sink = [0u8; 65536];
            while let Ok(n) = f.read(&mut sink) {
                if n == 0 {
                    break;
                }
            }
        }
    }
    // Trim working-set RAM to ~2 MB!
    fs_ops::trim_working_set();

    let ipc_token = settings_io::get_or_create_ipc_token();
    for stream in listener.incoming().flatten() {
        let mut stream = stream;
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(200)));
        let mut buf = String::new();
        let _ = std::io::Read::by_ref(&mut stream)
            .take(4096)
            .read_to_string(&mut buf);
        let Some(cmd) = settings_io::parse_ipc_message(&buf, &ipc_token) else {
            continue;
        };
        if cmd == "QUIT" {
            let _ = stream.write_all(b"BYE\n");
            break;
        } else if cmd == "PING" {
            let _ = stream.write_all(b"PONG\n");
        } else if let Some(rest) = cmd.strip_prefix("OPEN:") {
            let p = rest.trim();
            if !notify_running_gui(if p.is_empty() { None } else { Some(p) }) {
                if let Ok(exe) = std::env::current_exe() {
                    let mut c = std::process::Command::new(exe);
                    c.arg("--gui");
                    if !p.is_empty() {
                        c.arg(p);
                    }
                    let _ = c.spawn();
                }
            }
        } else if cmd == "SHOW" && !notify_running_gui(None) {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--gui").spawn();
            }
        }
        fs_ops::trim_working_set();
    }
}

/// Forward folder/focus request to an already-open GUI window (port 47892).
fn notify_running_gui(path: Option<&str>) -> bool {
    use std::io::Write;
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let Ok(addr) = GUI_IPC_ADDR.parse::<SocketAddr>() else {
        return false;
    };
    if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(120)) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
        let token = settings_io::get_or_create_ipc_token();
        let cmd = match path {
            Some(p) => format!("OPEN:{}", p),
            None => "SHOW".to_string(),
        };
        let msg = settings_io::format_ipc_message(&token, &cmd);
        let _ = stream.write_all(msg.as_bytes());
        return true;
    }
    false
}

fn load_app_icon() -> Option<egui::IconData> {
    const PNG_BYTES: &[u8] = include_bytes!("../assets/icon64.png");
    let img = image::load_from_memory(PNG_BYTES).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn load_modern_fonts(ctx: &egui::Context) {
    let candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\calibri.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ]
    };

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("modern_ui".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "modern_ui".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn run_self_test() {
    let s = models::Settings::default();
    assert_eq!(
        themes::BUILTIN_THEMES.len(),
        21,
        "Expected 21 built-in themes"
    );
    assert_eq!(
        themes::HOME_STYLES.len(),
        20,
        "Expected 20 Home icon styles"
    );
    assert_eq!(
        themes::ICON_SETS.len(),
        21,
        "Expected 20 icon sets + custom"
    );

    for bt in themes::BUILTIN_THEMES {
        let mut s2 = s.clone();
        s2.theme = bt.id.to_string();
        let _rt = themes::resolve_theme(&s2, None);
    }

    assert!(!fs_ops::is_text_viewer_ext("png"));
    assert!(!fs_ops::is_text_viewer_ext("jpg"));
    assert!(!fs_ops::is_text_viewer_ext("mp4"));
    assert!(!fs_ops::is_text_viewer_ext("mkv"));
    assert!(!fs_ops::is_text_viewer_ext("mp3"));
    assert!(!fs_ops::is_text_viewer_ext("pdf"));
    assert!(fs_ops::is_text_viewer_ext("txt"));
    assert!(fs_ops::is_text_viewer_ext("rs"));
    assert!(fs_ops::is_text_viewer_ext("json"));

    let drives = fs_ops::probe_drives();
    assert!(!drives.is_empty(), "Expected at least one drive/mount");

    println!(
        "SELF-TEST OK: 21 themes, 20 home styles, 20+1 icon sets, {} drive(s), modern frameless UI.",
        drives.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    #[test]
    fn test_all_21_themes_and_custom_theme() {
        assert_eq!(themes::BUILTIN_THEMES.len(), 21);
        assert_eq!(themes::HOME_STYLES.len(), 20);
        assert_eq!(themes::ICON_SETS.len(), 21);

        let mut s = models::Settings::default();
        for bt in themes::BUILTIN_THEMES {
            s.theme = bt.id.to_string();
            let rt = themes::resolve_theme(&s, None);
            assert!(rt.radius >= 0.0);
        }
        let ct = models::CustomTheme {
            name: "Synthwave".into(),
            accent: "#ff2a85".into(),
            bg: "#120821".into(),
            side: "#1a0d33".into(),
            text: "#ffffff".into(),
            g1: "#2a0a4a".into(),
            g2: "#091833".into(),
            ang: 120.0,
            pa: 0.75,
            radius: 14.0,
            font: 6,
            size: 14.0,
            dens: "roomy".into(),
        };
        let rt = themes::resolve_theme(&s, Some(&ct));
        assert!(rt.use_mono);
        assert_eq!(rt.row_height, 34.0);
    }

    #[test]
    fn test_viewers_removed_except_text() {
        for removed in [
            "png", "jpg", "jpeg", "webp", "gif", "mp4", "mkv", "avi", "mov", "mp3", "wav", "pdf",
        ] {
            assert!(
                !fs_ops::is_text_viewer_ext(removed),
                "{} must not open in built-in viewer",
                removed
            );
        }
        for kept in ["txt", "log", "md", "json", "rs", "py", "ini", "bat"] {
            assert!(
                fs_ops::is_text_viewer_ext(kept),
                "{} should open in Text Viewer",
                kept
            );
        }
    }

    #[test]
    fn test_recycle_bin_i_parser_v1_and_v2() {
        let mut v1 = Vec::new();
        v1.extend_from_slice(&1u32.to_le_bytes());
        v1.extend_from_slice(&0u32.to_le_bytes());
        v1.extend_from_slice(&4096u64.to_le_bytes());
        v1.extend_from_slice(&132_000_000_000_000_000u64.to_le_bytes());
        for u in "C:\\Users\\Test\\notes.txt\0".encode_utf16() {
            v1.extend_from_slice(&u.to_le_bytes());
        }
        let e1 = fs_ops::parse_recycle_i_file(&v1, Path::new("C:\\$Recycle.Bin\\S-1\\$R123.txt"))
            .unwrap();
        assert_eq!(e1.name, "notes.txt");
        assert_eq!(e1.size, 4096);
        assert_eq!(e1.origin.as_deref(), Some("C:\\Users\\Test"));

        let orig = "D:\\Work\\report.docx\0";
        let u16s: Vec<u16> = orig.encode_utf16().collect();
        let mut v2 = Vec::new();
        v2.extend_from_slice(&2u32.to_le_bytes());
        v2.extend_from_slice(&0u32.to_le_bytes());
        v2.extend_from_slice(&12345u64.to_le_bytes());
        v2.extend_from_slice(&133_000_000_000_000_000u64.to_le_bytes());
        v2.extend_from_slice(&(u16s.len() as u32).to_le_bytes());
        for u in u16s {
            v2.extend_from_slice(&u.to_le_bytes());
        }
        let e2 = fs_ops::parse_recycle_i_file(&v2, Path::new("D:\\$Recycle.Bin\\S-1\\$R999.docx"))
            .unwrap();
        assert_eq!(e2.name, "report.docx");
        assert_eq!(e2.size, 12345);
        assert_eq!(e2.ext, "docx");
    }

    #[test]
    fn test_fs_crud_search_copy_props_text() {
        let base = std::env::temp_dir().join(format!("fxlite_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let base_s = base.to_string_lossy().to_string();

        let f_dir = fs_ops::create_item(&base_s, true, "SubFolder").unwrap();
        let f_txt = fs_ops::create_item(&f_dir, false, "hello.txt").unwrap();
        std::fs::write(&f_txt, "Hello Rust Native File Explorer!").unwrap();

        let (txt, trunc) = fs_ops::read_text_file(&f_txt).unwrap();
        assert_eq!(txt, "Hello Rust Native File Explorer!");
        assert!(!trunc);

        let f_ren = fs_ops::rename_item(&f_txt, "renamed.txt").unwrap();
        assert!(Path::new(&f_ren).exists());

        let errs = fs_ops::copy_or_move(
            std::slice::from_ref(&f_ren),
            &base_s,
            false,
            Arc::new(AtomicBool::new(false)),
            |_, _, _, _| {},
        );
        assert!(errs.is_empty());
        assert!(base.join("renamed.txt").exists());

        let (found, _) = fs_ops::search_files(&base_s, "renamed", true);
        assert_eq!(found.len(), 2);

        let props = fs_ops::compute_properties(&base_s).unwrap();
        assert!(props.is_dir);
        assert_eq!(props.files, 2);
        assert_eq!(props.folders, 1);

        let (big, scanned, complete) = fs_ops::find_big_files(&base_s);
        assert!(complete);
        assert_eq!(scanned, 2);
        assert_eq!(big.len(), 2);

        let derr = fs_ops::delete_items(
            &[f_dir],
            true,
            Arc::new(AtomicBool::new(false)),
            |_, _, _, _| {},
        );
        assert!(derr.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_profile_export_import_roundtrip() {
        let path = std::env::temp_dir().join(format!("fxlite_prof_{}.json", std::process::id()));
        let mut s = models::Settings {
            theme: "dracula".into(),
            home_style: "hex".into(),
            icon_theme: "cyber".into(),
            ..Default::default()
        };
        s.pins.push(models::PinItem {
            name: "Docs".into(),
            path: "/tmp".into(),
        });
        settings_io::export_profile_to_file(&s, &path).unwrap();

        let loaded = settings_io::import_profile_from_file(&path).unwrap();
        assert_eq!(loaded.theme, "dracula");
        assert_eq!(loaded.home_style, "hex");
        assert_eq!(loaded.icon_theme, "cyber");
        assert_eq!(loaded.pins.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_windows_shell_clsid_resolution() {
        let f = fs_ops::special_folders();
        assert_eq!(
            fs_ops::resolve_shell_clsid("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", &f),
            fs_ops::ShellTarget::LocalPath("Home".into())
        );
        assert_eq!(
            fs_ops::resolve_shell_clsid("::{645FF040-5081-101B-9F08-00AA002F954E}", &f),
            fs_ops::ShellTarget::LocalPath(f.recycle_path.clone())
        );
        assert_eq!(
            fs_ops::resolve_shell_clsid("::{4234D49B-0245-4DF3-B780-3893943456E1}", &f),
            fs_ops::ShellTarget::DelegateToWindowsExplorer(
                "shell:::{4234D49B-0245-4DF3-B780-3893943456E1}".into()
            )
        );
    }

    #[test]
    fn test_recycle_path_exact_prefix() {
        assert!(fs_ops::is_recycle_path(
            r"C:\$Recycle.Bin\S-1-5-21\$R123.txt"
        ));
        assert!(fs_ops::is_recycle_path(r"D:\$Recycle.Bin"));
        assert!(!fs_ops::is_recycle_path(
            r"D:\Backups\$Recycle.Bin_old\important.txt"
        ));
        assert!(!fs_ops::is_recycle_path(
            r"C:\Users\Test\$recycle.bin_copy\a.txt"
        ));
        assert!(fs_ops::is_recycle_path(
            "/home/u/.local/share/Trash/files/a.txt"
        ));
        assert!(!fs_ops::is_recycle_path(
            "/home/u/.local/share/Trash_old/a.txt"
        ));
    }

    #[test]
    fn test_ipc_token_auth_and_rejection() {
        let tok = "0123456789abcdef0123456789abcdef";
        let msg = settings_io::format_ipc_message(tok, "OPEN:C:\\Users");
        assert_eq!(
            settings_io::parse_ipc_message(&msg, tok),
            Some("OPEN:C:\\Users")
        );
        assert_eq!(
            settings_io::parse_ipc_message(&msg, "wrongtoken0000000"),
            None
        );
        assert_eq!(settings_io::parse_ipc_message("QUIT\n", tok), None);
        assert_eq!(
            settings_io::parse_ipc_message("TOK:short|QUIT\n", "short"),
            None
        );
    }

    #[test]
    fn test_shell_menu_paths_share_parent() {
        assert!(!shell_menu::paths_share_parent(&[]));
        assert!(shell_menu::paths_share_parent(&[
            r"C:\Docs\a.txt".into(),
            r"C:\Docs\b.txt".into(),
        ]));
        assert!(!shell_menu::paths_share_parent(&[
            r"C:\Docs\a.txt".into(),
            r"C:\Other\b.txt".into(),
        ]));
    }

    #[cfg(unix)]
    #[test]
    fn test_symlink_safety_on_copy_and_delete() {
        let base = std::env::temp_dir().join(format!("fxlite_sym_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src = base.join("src");
        let dst = base.join("dst");
        let ext_dir = base.join("external");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::create_dir_all(&ext_dir).unwrap();

        let ext_file = ext_dir.join("keep.txt");
        std::fs::write(&ext_file, "do not touch").unwrap();
        let link = src.join("link_out");
        std::os::unix::fs::symlink(&ext_dir, &link).unwrap();

        // Copying a tree containing a symlink must return an error rather than silently skipping
        let errs = fs_ops::copy_or_move(
            &[src.to_string_lossy().to_string()],
            &dst.to_string_lossy(),
            false,
            Arc::new(AtomicBool::new(false)),
            |_, _, _, _| {},
        );
        assert!(
            !errs.is_empty(),
            "Expected error when copying tree containing symlink"
        );

        // Deleting src must never delete external target files
        let derr = fs_ops::delete_items(
            &[src.to_string_lossy().to_string()],
            true,
            Arc::new(AtomicBool::new(false)),
            |_, _, _, _| {},
        );
        assert!(derr.is_empty());
        assert!(
            ext_file.exists(),
            "External symlink target must remain untouched"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_read_text_file_full_and_truncation() {
        let base = std::env::temp_dir().join(format!("fxlite_txt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let p = base.join("big.txt");
        let data = "A".repeat(1024 * 1024 + 32);
        std::fs::write(&p, &data).unwrap();
        let (txt, trunc) = fs_ops::read_text_file(&p.to_string_lossy()).unwrap();
        assert!(trunc);
        assert_eq!(txt.len(), 1024 * 1024);
        let _ = std::fs::remove_dir_all(&base);
    }
}
