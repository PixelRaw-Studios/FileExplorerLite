use crate::assets_cache::{self, AssetsCache};
use crate::fs_ops;
use crate::models::{
    base_name, fmt_size, parent_of, BgEvent, BigFileEntry, ClipAction, ClipboardState, CustomTheme,
    DialogKind, DriveInfo, FileEntry, OpProgress, PendingAction, PinItem, PropertiesData, Settings,
    SortKey, SpecialFolders, TabState, TextViewerState, ToastItem,
};
use crate::repair;
use crate::settings_io;
use crate::themes::{find_builtin, resolve_theme, ResolvedTheme};
use crate::ui::{background, file_view, home, modals, settings_drawer, sidebar, topbar};
use egui::{CursorIcon, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

pub struct FileExplorerApp {
    pub settings: Settings,
    pub assets: AssetsCache,
    pub folders: SpecialFolders,
    pub drives: Vec<DriveInfo>,
    pub drives_complete: bool,
    pub is_low_end: bool,
    pub is_very_low_end: bool,
    pub is_admin: bool,
    pub is_default_explorer: bool,
    pub force_quit: bool,
    last_visuals_key: String,
    last_frame_at: Instant,

    pub tabs: Vec<TabState>,
    pub active_tab_id: u64,
    next_tab_id: u64,
    next_req_id: u64,

    pub address_text: String,
    pub search_text: String,
    pub editing_address: bool,
    pub focus_address: bool,
    pub focus_search: bool,
    pub text_input_focused: bool,

    pub clipboard: Option<ClipboardState>,
    pub op_progress: OpProgress,
    pub op_cancel: Arc<AtomicBool>,

    pub settings_open: bool,
    pub ext_input: String,
    pub ext_color_input: String,

    pub studio_open: bool,
    pub studio_editing: Option<String>,
    pub studio_base: String,
    pub studio_draft: CustomTheme,

    pub text_viewer: TextViewerState,
    pub properties: Option<PropertiesData>,
    pub dialog: Option<DialogKind>,
    pub toasts: Vec<ToastItem>,

    pub repair_open: bool,
    pub repair_running: bool,
    pub repair_log: Vec<String>,
    pub repair_cancel: Arc<AtomicBool>,
    pub rp_settings: bool,
    pub rp_temp: bool,
    pub rp_usb: bool,
    pub rp_icon: bool,
    pub rp_sfc: bool,
    pub rp_chk: bool,
    pub rp_target: String,

    pub big_files_open: bool,
    pub big_files_loading: bool,
    pub big_files_root: String,
    pub big_files: Vec<BigFileEntry>,
    pub big_files_scanned: usize,
    pub big_files_complete: bool,
    pub big_files_req_id: u64,
    pub active_op_id: u64,

    pub pending_reveal: Option<String>,
    sidebar_dragging: bool,
    pub marquee_start: Option<Pos2>,
    pub marquee_base_sel: HashSet<String>,
    win_rgn_size: (i32, i32),

    tx: Sender<BgEvent>,
    rx: Receiver<BgEvent>,
}

impl FileExplorerApp {
    pub fn new(initial_path: Option<String>) -> Self {
        let total_mem = fs_ops::get_total_mem_bytes();
        let is_low_end = total_mem > 0 && total_mem <= (3.2 * 1_073_741_824.0) as u64;
        let is_very_low_end = total_mem > 0 && total_mem <= (2.2 * 1_073_741_824.0) as u64;
        let (mut settings, _first_run, repaired) = settings_io::load_settings(is_low_end);
        settings.startup = fs_ops::is_startup_enabled();

        let folders = fs_ops::special_folders();
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            settings,
            assets: AssetsCache::default(),
            folders,
            drives: Vec::new(),
            drives_complete: false,
            is_low_end,
            is_very_low_end,
            is_admin: fs_ops::is_admin(),
            is_default_explorer: fs_ops::is_default_explorer(),
            force_quit: false,
            last_visuals_key: String::new(),
            last_frame_at: Instant::now(),
            tabs: Vec::new(),
            active_tab_id: 1,
            next_tab_id: 1,
            next_req_id: 1,
            address_text: "Home".to_string(),
            search_text: String::new(),
            editing_address: false,
            focus_address: false,
            focus_search: false,
            text_input_focused: false,
            clipboard: None,
            op_progress: OpProgress::default(),
            op_cancel: Arc::new(AtomicBool::new(false)),
            settings_open: false,
            ext_input: String::new(),
            ext_color_input: String::new(),
            studio_open: false,
            studio_editing: None,
            studio_base: "macos-liquid-dark".to_string(),
            studio_draft: CustomTheme::default(),
            text_viewer: TextViewerState::default(),
            properties: None,
            dialog: None,
            toasts: Vec::new(),
            repair_open: false,
            repair_running: false,
            repair_log: Vec::new(),
            repair_cancel: Arc::new(AtomicBool::new(false)),
            rp_settings: true,
            rp_temp: true,
            rp_usb: true,
            rp_icon: false,
            rp_sfc: false,
            rp_chk: false,
            rp_target: String::new(),
            big_files_open: false,
            big_files_loading: false,
            big_files_root: String::new(),
            big_files: Vec::new(),
            big_files_scanned: 0,
            big_files_complete: false,
            big_files_req_id: 0,
            active_op_id: 0,
            pending_reveal: None,
            sidebar_dragging: false,
            marquee_start: None,
            marquee_base_sel: HashSet::new(),
            win_rgn_size: (0, 0),
            tx,
            rx,
        };

        if repaired {
            app.toast(
                "Your settings file was damaged and has been restored automatically.",
                false,
            );
        }

        let start = initial_path.unwrap_or_else(|| "Home".to_string());
        app.new_tab(&start);
        app.refresh_drives();
        app
    }

    pub fn save_settings(&self) {
        let _ = settings_io::save_settings(&self.settings);
    }

    /// Start the tiny local GUI IPC listener (127.0.0.1:47891) so opening any folder or
    /// launching the app again wakes this warm instance instantaneously instead of cold-starting!
    pub fn ensure_bg_server_running() {
        use std::net::{SocketAddr, TcpStream};
        use std::time::Duration;
        if let Ok(addr) = "127.0.0.1:47891".parse::<SocketAddr>() {
            if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
                return;
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--background").spawn();
        }
    }

    pub fn stop_bg_server() {
        use std::io::Write;
        use std::net::{SocketAddr, TcpStream};
        use std::time::Duration;
        if let Ok(addr) = "127.0.0.1:47891".parse::<SocketAddr>() {
            if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(120)) {
                let tok = settings_io::get_or_create_ipc_token();
                let msg = settings_io::format_ipc_message(&tok, "QUIT");
                let _ = stream.write_all(msg.as_bytes());
            }
        }
    }

    pub fn start_ipc_server(&self, ctx: egui::Context) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            use std::io::Read;
            use std::net::TcpListener;
            let Ok(listener) = TcpListener::bind("127.0.0.1:47892") else {
                return;
            };
            let ipc_token = settings_io::get_or_create_ipc_token();
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(250)));
                let mut buf = String::new();
                let _ = stream.by_ref().take(4096).read_to_string(&mut buf);
                let Some(line) = settings_io::parse_ipc_message(&buf, &ipc_token) else {
                    continue;
                };
                let path = if let Some(rest) = line.strip_prefix("OPEN:") {
                    let trimmed = rest.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                } else if line == "SHOW" {
                    None
                } else {
                    continue;
                };
                let _ = tx.send(BgEvent::ShowWindow { path });
                ctx.request_repaint();
            }
        });
    }

    pub fn toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toasts.push(ToastItem {
            message: msg.into(),
            is_error,
            created: Instant::now(),
            duration_secs: if is_error { 5.5 } else { 3.2 },
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn active_tab(&self) -> Option<&TabState> {
        self.tabs.iter().find(|t| t.id == self.active_tab_id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut TabState> {
        self.tabs.iter_mut().find(|t| t.id == self.active_tab_id)
    }

    pub fn new_tab(&mut self, path: &str) {
        if self.tabs.len() >= 8 {
            self.toast("Maximum 8 tabs (saves memory)", true);
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(TabState::new(id));
        self.active_tab_id = id;
        self.go(path, true);
    }

    pub fn switch_tab(&mut self, id: u64) {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_tab_id = id;
            self.sync_address_bar();
        }
    }

    pub fn close_tab(&mut self, id: u64) {
        if self.tabs.len() <= 1 {
            return;
        }
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(pos);
            if self.active_tab_id == id {
                let next_idx = pos.saturating_sub(1).min(self.tabs.len() - 1);
                self.active_tab_id = self.tabs[next_idx].id;
            }
            self.sync_address_bar();
        }
    }

    pub fn sync_address_bar(&mut self) {
        if let Some(t) = self.active_tab() {
            self.address_text = match &t.search {
                Some(q) => format!("Search: {}", q),
                None => t.path.clone(),
            };
        }
    }

    pub fn refresh_drives(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let drives = fs_ops::probe_drives();
            let _ = tx.send(BgEvent::DrivesLoaded {
                drives,
                complete: true,
            });
        });
    }

    pub fn go(&mut self, path: &str, no_push: bool) {
        let resolved_owned = match fs_ops::resolve_shell_clsid(path, &self.folders) {
            fs_ops::ShellTarget::LocalPath(p) => p,
            fs_ops::ShellTarget::DelegateToWindowsExplorer(uri) => {
                match fs_ops::open_shell_virtual_folder(&uri) {
                    Ok(()) => {
                        self.toast("Opened Windows virtual folder in Windows Explorer", false)
                    }
                    Err(e) => self.toast(e, true),
                }
                return;
            }
        };
        let path = resolved_owned.as_str();
        let prev = self
            .active_tab()
            .map(|t| t.path.clone())
            .unwrap_or_else(|| "Home".to_string());

        if path.eq_ignore_ascii_case("Home") {
            if let Some(t) = self.active_tab_mut() {
                if !no_push && prev != "Home" {
                    t.hist.push(prev);
                    t.fwd.clear();
                }
                t.path = "Home".to_string();
                t.items.clear();
                t.view.clear();
                t.selected.clear();
                t.anchor = None;
                t.search = None;
                t.recycle = false;
                t.loading = false;
            }
            self.sync_address_bar();
            return;
        }

        let norm = fs_ops::norm_path(path);
        if !no_push && !prev.eq_ignore_ascii_case(&norm) {
            if let Some(t) = self.active_tab_mut() {
                t.hist.push(prev);
                if t.hist.len() > 100 {
                    t.hist.remove(0);
                }
                t.fwd.clear();
            }
        }
        self.load_dir(&norm);
    }

    pub fn load_dir(&mut self, path: &str) {
        let req_id = self.next_req_id;
        self.next_req_id += 1;
        let tab_id = self.active_tab_id;
        let path_owned = path.to_string();
        let recycle = fs_ops::is_recycle_path(&path_owned);

        if let Some(t) = self.active_tab_mut() {
            t.req_id = req_id;
            t.loading = true;
            t.search = None;
        }

        let tx = self.tx.clone();
        let drives = self.drives.clone();
        let very_low = self.is_very_low_end;
        std::thread::spawn(move || {
            let result = if recycle {
                Ok(fs_ops::list_recycle_bin(&drives, very_low))
            } else {
                fs_ops::list_dir(&path_owned)
            };
            let _ = tx.send(BgEvent::DirLoaded {
                tab_id,
                req_id,
                path: path_owned,
                recycle,
                result,
            });
        });
    }

    pub fn reload(&mut self) {
        let path = self
            .active_tab()
            .map(|t| t.path.clone())
            .unwrap_or_else(|| "Home".into());
        if path == "Home" {
            self.refresh_drives();
        } else {
            if fs_ops::is_recycle_path(&path) {
                fs_ops::clear_recycle_cache();
            }
            self.load_dir(&path);
        }
    }

    pub fn go_back(&mut self) {
        let prev = self.active_tab_mut().and_then(|t| {
            let p = t.hist.pop()?;
            t.fwd.push(t.path.clone());
            Some(p)
        });
        if let Some(p) = prev {
            self.go(&p, true);
        }
    }

    pub fn go_fwd(&mut self) {
        let next = self.active_tab_mut().and_then(|t| {
            let p = t.fwd.pop()?;
            t.hist.push(t.path.clone());
            Some(p)
        });
        if let Some(p) = next {
            self.go(&p, true);
        }
    }

    pub fn go_up(&mut self) {
        if let Some(t) = self.active_tab() {
            if t.path != "Home" {
                let par = parent_of(&t.path);
                self.go(&par, false);
            }
        }
    }

    pub fn toggle_view(&mut self) {
        self.settings.view = match self.settings.view.as_str() {
            "details" => "grid".to_string(),
            "grid" => "list".to_string(),
            "list" => "tiles".to_string(),
            _ => "details".to_string(),
        };
        self.save_settings();
    }

    pub fn sort_by(&mut self, key: SortKey) {
        if let Some(t) = self.active_tab_mut() {
            if t.sort_key == key {
                t.sort_dir *= -1;
            } else {
                t.sort_key = key;
                t.sort_dir = match key {
                    SortKey::Mtime | SortKey::Size => -1,
                    _ => 1,
                };
            }
        }
        self.rebuild_active_view();
    }

    pub fn rebuild_active_view(&mut self) {
        let show_hidden = self.settings.show_hidden;
        if let Some(t) = self.active_tab_mut() {
            rebuild_tab_view(t, show_hidden);
        }
    }

    pub fn select_index(&mut self, idx: usize, ctrl: bool, shift: bool) {
        if let Some(t) = self.active_tab_mut() {
            if idx >= t.view.len() {
                return;
            }
            if shift {
                if let Some(anc) = t.anchor {
                    let (a, b) = if anc <= idx { (anc, idx) } else { (idx, anc) };
                    if !ctrl {
                        t.selected.clear();
                    }
                    for k in a..=b {
                        t.selected.insert(t.view[k].path.clone());
                    }
                    return;
                }
            }
            let path = t.view[idx].path.clone();
            if ctrl {
                if !t.selected.remove(&path) {
                    t.selected.insert(path);
                }
                t.anchor = Some(idx);
            } else {
                t.selected.clear();
                t.selected.insert(path);
                t.anchor = Some(idx);
            }
        }
    }

    pub fn select_all(&mut self) {
        if let Some(t) = self.active_tab_mut() {
            t.selected = t.view.iter().map(|f| f.path.clone()).collect();
        }
    }

    pub fn selected_items(&self) -> Vec<FileEntry> {
        self.active_tab()
            .map(|t| {
                t.view
                    .iter()
                    .filter(|f| t.selected.contains(&f.path))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn open_item(&mut self, entry: &FileEntry) {
        if self.active_tab().map(|t| t.recycle).unwrap_or(false) {
            return;
        }
        if entry.is_dir {
            self.go(&entry.path, false);
            return;
        }
        // Only text/code files open in built-in Text Viewer.
        // Images, videos, audio, and PDFs open directly in the OS default app.
        if fs_ops::is_text_viewer_ext(&entry.ext) {
            self.open_text_viewer(entry);
        } else if let Err(e) = fs_ops::open_default(&entry.path) {
            self.toast(e, true);
        }
    }

    pub fn open_text_viewer(&mut self, entry: &FileEntry) {
        self.text_viewer = TextViewerState {
            open: true,
            title: entry.name.clone(),
            path: entry.path.clone(),
            content: String::new(),
            truncated: false,
            loading: true,
        };
        let path = entry.path.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = fs_ops::read_text_file(&path);
            let _ = tx.send(BgEvent::TextLoaded { path, result: res });
        });
    }

    pub fn do_search(&mut self, query: &str) {
        let Some((tab_id, mut root)) = self.active_tab().map(|t| (t.id, t.path.clone())) else {
            return;
        };
        if root == "Home" {
            if !self.folders.home.is_empty() {
                root = self.folders.home.clone();
            } else if let Some(d) = self.drives.first() {
                root = d.letter.clone();
            } else {
                self.toast("Open a folder or drive first", false);
                return;
            }
            if let Some(tm) = self.active_tab_mut() {
                tm.path = root.clone();
            }
            self.sync_address_bar();
        }
        if query.is_empty() {
            self.load_dir(&root);
            return;
        }
        let req_id = self.next_req_id;
        self.next_req_id += 1;
        let q = query.to_string();
        let low = self.is_low_end;

        if let Some(tm) = self.active_tab_mut() {
            tm.req_id = req_id;
            tm.loading = true;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let (files, truncated) = fs_ops::search_files(&root, &q, low);
            let _ = tx.send(BgEvent::SearchDone {
                tab_id,
                req_id,
                query: q,
                truncated,
                result: Ok(files),
            });
        });
    }

    pub fn set_clipboard(&mut self, action: ClipAction) {
        let sel = self.selected_items();
        if sel.is_empty() {
            return;
        }
        let paths: Vec<String> = sel.iter().map(|f| f.path.clone()).collect();
        let set: HashSet<String> = paths.iter().cloned().collect();
        let count = paths.len();
        self.clipboard = Some(ClipboardState { action, paths, set });
        self.toast(
            format!(
                "{} {} item(s)",
                if action == ClipAction::Cut {
                    "Cut"
                } else {
                    "Copied"
                },
                count
            ),
            false,
        );
    }

    pub fn paste_clipboard(&mut self) {
        if self.op_progress.active {
            self.toast("An operation is already in progress", true);
            return;
        }
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        let Some(t) = self.active_tab() else { return };
        if t.path == "Home" || t.recycle {
            return;
        }
        let target = t.path.clone();
        self.active_op_id += 1;
        let op_id = self.active_op_id;
        let is_cut = clip.action == ClipAction::Cut;
        let title = if is_cut { "Moving..." } else { "Copying..." }.to_string();
        self.op_progress = OpProgress {
            active: true,
            title: title.clone(),
            pct: 0,
            detail: "Preparing...".to_string(),
            speed_label: String::new(),
            speed_samples: Vec::new(),
            speed_peak: 1.0,
            speed_is_items: false,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.op_cancel = cancel.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let tx_p = tx.clone();
            let title_p = title.clone();
            let errors = fs_ops::copy_or_move(
                &clip.paths,
                &target,
                is_cut,
                cancel,
                |pct, detail, speed_val, speed_is_items| {
                    let _ = tx_p.send(BgEvent::OpProgressUpdate {
                        op_id,
                        title: title_p.clone(),
                        pct,
                        detail,
                        speed_val,
                        speed_is_items,
                    });
                },
            );
            let _ = tx.send(BgEvent::OpFinished {
                op_id,
                ok_msg: Some("Done".to_string()),
                clear_clip: is_cut && errors.is_empty(),
                errors,
                reload_dir: true,
            });
        });
    }

    pub fn cancel_current_op(&self) {
        self.op_cancel.store(true, Ordering::Relaxed);
    }

    pub fn open_native_items_menu(&self, paths: Vec<String>, shift_held: bool) {
        if paths.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let outcome = crate::shell_menu::show_items_context_menu(&paths, shift_held);
            let _ = tx.send(BgEvent::ShellMenuDone(outcome));
        });
    }

    pub fn open_native_bg_menu(&self, dir_path: String, shift_held: bool) {
        if dir_path.is_empty() || dir_path == "Home" {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let outcome = crate::shell_menu::show_background_context_menu(&dir_path, shift_held);
            let _ = tx.send(BgEvent::ShellMenuDone(outcome));
        });
    }

    pub fn open_confirm(
        &mut self,
        message: String,
        danger: bool,
        ok_label: &str,
        action: PendingAction,
    ) {
        self.dialog = Some(DialogKind::Confirm {
            message,
            danger,
            ok_label: ok_label.to_string(),
            action,
        });
    }

    pub fn confirm_delete(&mut self, permanent: bool) {
        let sel = self.selected_items();
        if sel.is_empty() {
            return;
        }
        let item_desc = if sel.len() == 1 {
            format!("\"{}\"", sel[0].name)
        } else {
            format!("{} items", sel.len())
        };
        let msg = if permanent {
            format!("Permanently delete {}? This cannot be undone.", item_desc)
        } else {
            format!("Move {} to the Recycle Bin?", item_desc)
        };
        let paths = sel.into_iter().map(|f| f.path).collect();
        self.open_confirm(
            msg,
            permanent,
            "Delete",
            PendingAction::Delete { paths, permanent },
        );
    }

    pub fn confirm_empty_bin(&mut self) {
        self.open_confirm(
            "Permanently delete everything in the Recycle Bin?".to_string(),
            true,
            "Empty",
            PendingAction::EmptyRecycleBin,
        );
    }

    pub fn confirm_reset_settings(&mut self) {
        self.open_confirm(
            "Reset ALL settings to defaults? (a backup copy is kept)".to_string(),
            true,
            "Reset",
            PendingAction::ResetSettings,
        );
    }

    pub fn prompt_create(&mut self, is_folder: bool) {
        if self
            .active_tab()
            .map(|t| t.path == "Home" || t.recycle)
            .unwrap_or(true)
        {
            return;
        }
        self.dialog = Some(DialogKind::Prompt {
            title: if is_folder {
                "New folder"
            } else {
                "New text document"
            }
            .into(),
            value: if is_folder {
                "New Folder"
            } else {
                "New Text Document.txt"
            }
            .into(),
            select_base: !is_folder,
            action: if is_folder {
                PendingAction::CreateFolder
            } else {
                PendingAction::CreateFile
            },
        });
    }

    pub fn prompt_rename(&mut self) {
        let sel = self.selected_items();
        if sel.len() != 1 {
            return;
        }
        self.dialog = Some(DialogKind::Prompt {
            title: "Rename".into(),
            value: sel[0].name.clone(),
            select_base: true,
            action: PendingAction::Rename {
                old_path: sel[0].path.clone(),
            },
        });
    }

    pub fn prompt_change_icon(&mut self, path: &str) {
        let cur = self
            .settings
            .path_icons
            .get(path)
            .cloned()
            .unwrap_or_default();
        self.dialog = Some(DialogKind::Prompt {
            title: "Custom icon: #hex color or image path (empty = default)".into(),
            value: cur,
            select_base: false,
            action: PendingAction::ChangeIcon {
                path: path.to_string(),
            },
        });
    }

    pub fn pin_folder(&mut self, entry: &FileEntry) {
        if !entry.is_dir {
            return;
        }
        if !self
            .settings
            .pins
            .iter()
            .any(|p| p.path.eq_ignore_ascii_case(&entry.path))
        {
            self.settings.pins.push(PinItem {
                name: entry.name.clone(),
                path: entry.path.clone(),
            });
            self.save_settings();
            self.toast("Pinned to Quick Access", false);
        }
    }

    pub fn show_properties(&mut self) {
        let sel = self.selected_items();
        if sel.len() != 1 {
            return;
        }
        let f = &sel[0];
        self.properties = Some(PropertiesData {
            name: f.name.clone(),
            path: f.path.clone(),
            type_label: f.type_label(),
            location: parent_of(&f.path),
            size: f.size,
            size_on_disk: 0,
            files: 0,
            folders: 0,
            partial: false,
            created: String::new(),
            modified: String::new(),
            is_dir: f.is_dir,
            loading: true,
        });
        let path = f.path.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = fs_ops::compute_properties(&path);
            let _ = tx.send(BgEvent::PropsDone { path, result: res });
        });
    }

    pub fn restore_selected(&mut self) {
        let paths: Vec<String> = self.selected_items().into_iter().map(|f| f.path).collect();
        if paths.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let errs = fs_ops::restore_recycle_items(&paths);
            let _ = tx.send(BgEvent::OpFinished {
                op_id: 0,
                ok_msg: Some("Restored".to_string()),
                errors: errs,
                clear_clip: false,
                reload_dir: true,
            });
        });
    }

    pub fn open_theme_studio(&mut self, edit_current: bool) {
        let cur = self
            .settings
            .theme
            .strip_prefix("custom:")
            .and_then(|n| self.settings.custom_themes.iter().find(|c| c.name == n))
            .cloned();
        if edit_current {
            if let Some(c) = cur {
                self.studio_editing = Some(c.name.clone());
                self.studio_draft = c;
            } else {
                self.studio_editing = None;
                let bt = find_builtin(&self.settings.theme);
                self.studio_base = bt.id.to_string();
                self.studio_draft = CustomTheme {
                    name: "My theme".into(),
                    accent: bt.accent.into(),
                    bg: bt.bg.into(),
                    side: bt.side.into(),
                    text: bt.text.into(),
                    g1: bt.g1.into(),
                    g2: bt.g2.into(),
                    ..CustomTheme::default()
                };
            }
        } else {
            self.studio_editing = None;
            let bt = find_builtin(&self.settings.theme);
            self.studio_base = bt.id.to_string();
            self.studio_draft = CustomTheme {
                name: "My theme".into(),
                accent: bt.accent.into(),
                bg: bt.bg.into(),
                side: bt.side.into(),
                text: bt.text.into(),
                g1: bt.g1.into(),
                g2: bt.g2.into(),
                ..CustomTheme::default()
            };
        }
        self.settings_open = false;
        self.studio_open = true;
    }

    pub fn save_theme_studio(&mut self) {
        let mut c = self.studio_draft.clone();
        settings_io::sanitize_custom_theme(&mut c);
        if let Some(old) = self.studio_editing.take() {
            self.settings.custom_themes.retain(|x| x.name != old);
        }
        let base_name = c.name.clone();
        let mut idx = 2;
        while self.settings.custom_themes.iter().any(|x| x.name == c.name) {
            c.name = format!("{} {}", base_name.chars().take(18).collect::<String>(), idx);
            idx += 1;
        }
        let saved_name = c.name.clone();
        self.settings.custom_themes.push(c);
        self.settings.theme = format!("custom:{}", saved_name);
        self.studio_open = false;
        self.save_settings();
        self.toast(format!("Theme saved: {}", saved_name), false);
    }

    pub fn export_profile(&mut self) {
        #[cfg(windows)]
        {
            if let Some(path) = fs_ops::win_pick_json_file(true, "FileExplorerLite_Profile.json") {
                match settings_io::export_profile_to_file(&self.settings, &path) {
                    Ok(()) => self.toast(format!("Profile exported to {}", path.display()), false),
                    Err(e) => self.toast(e, true),
                }
            }
        }
        #[cfg(not(windows))]
        {
            let default_path = PathBuf::from(&self.folders.downloads)
                .join("FileExplorerLite_Profile.json")
                .to_string_lossy()
                .to_string();
            self.dialog = Some(DialogKind::Prompt {
                title: "Export profile path".into(),
                value: default_path,
                select_base: false,
                action: PendingAction::ExportProfile,
            });
        }
    }

    pub fn import_profile(&mut self) {
        #[cfg(windows)]
        {
            if let Some(path) = fs_ops::win_pick_json_file(false, "FileExplorerLite_Profile.json") {
                match settings_io::import_profile_from_file(&path) {
                    Ok(s) => {
                        self.settings = s;
                        self.save_settings();
                        self.rebuild_active_view();
                        self.toast(
                            format!("Profile loaded (theme: {})", self.settings.theme),
                            false,
                        );
                    }
                    Err(e) => self.toast(e, true),
                }
            }
        }
        #[cfg(not(windows))]
        {
            let default_path = PathBuf::from(&self.folders.downloads)
                .join("FileExplorerLite_Profile.json")
                .to_string_lossy()
                .to_string();
            self.dialog = Some(DialogKind::Prompt {
                title: "Load profile JSON path".into(),
                value: default_path,
                select_base: false,
                action: PendingAction::ImportProfile,
            });
        }
    }

    pub fn pick_wallpaper(&mut self) {
        #[cfg(windows)]
        {
            if let Some(path) = fs_ops::win_pick_image_file() {
                match assets_cache::encode_image_to_data_url(&path, 1280, true) {
                    Ok(data_url) => {
                        self.settings.wallpaper = data_url;
                        self.save_settings();
                        self.toast("Wallpaper updated", false);
                    }
                    Err(e) => self.toast(e, true),
                }
            }
        }
        #[cfg(not(windows))]
        {
            self.dialog = Some(DialogKind::Prompt {
                title: "Wallpaper image file path (PNG/JPG/BMP)".into(),
                value: String::new(),
                select_base: false,
                action: PendingAction::PickWallpaper,
            });
        }
    }

    pub fn pick_ww_icon(&mut self, key: &str) {
        #[cfg(windows)]
        {
            if let Some(path) = fs_ops::win_pick_image_file() {
                match assets_cache::encode_image_to_data_url(&path, 64, false) {
                    Ok(data_url) => {
                        self.settings.ww_icons.insert(key.to_string(), data_url);
                        self.save_settings();
                        self.toast(format!("Icon updated for {}", key), false);
                    }
                    Err(e) => self.toast(e, true),
                }
            }
        }
        #[cfg(not(windows))]
        {
            self.dialog = Some(DialogKind::Prompt {
                title: format!("Icon image path for {}", key),
                value: String::new(),
                select_base: false,
                action: PendingAction::PickWwIcon {
                    key: key.to_string(),
                },
            });
        }
    }

    pub fn pick_ext_icon(&mut self, ext: &str) {
        #[cfg(windows)]
        {
            if let Some(path) = fs_ops::win_pick_image_file() {
                match assets_cache::encode_image_to_data_url(&path, 64, false) {
                    Ok(data_url) => {
                        self.settings.ext_icons.insert(ext.to_string(), data_url);
                        self.ext_input.clear();
                        self.save_settings();
                        self.toast(format!("Icon updated for .{}", ext), false);
                    }
                    Err(e) => self.toast(e, true),
                }
            }
        }
        #[cfg(not(windows))]
        {
            self.dialog = Some(DialogKind::Prompt {
                title: format!("Icon image path for .{}", ext),
                value: String::new(),
                select_base: false,
                action: PendingAction::PickExtIcon {
                    ext: ext.to_string(),
                },
            });
        }
    }

    pub fn open_repair_modal(&mut self) {
        self.is_admin = fs_ops::is_admin();
        self.repair_open = true;
    }

    pub fn trigger_repair_all(&mut self) {
        if self.repair_running {
            self.toast("A repair is already running", true);
            return;
        }
        let mut tasks = Vec::new();
        if self.rp_settings {
            tasks.push(("settings".into(), String::new()));
        }
        if self.rp_temp {
            tasks.push(("temp".into(), String::new()));
        }
        if self.rp_usb {
            let usbs: Vec<String> = self
                .drives
                .iter()
                .filter(|d| d.drive_type == 2)
                .map(|d| d.mounted.clone())
                .collect();
            for m in usbs {
                tasks.push(("lnkclean".into(), m.clone()));
                tasks.push(("unhide".into(), m));
            }
        }
        if self.rp_icon {
            tasks.push(("iconcache".into(), String::new()));
        }
        if self.rp_sfc {
            tasks.push(("sfc".into(), String::new()));
        }
        if self.rp_chk {
            for d in self.drives.iter().filter(|d| d.drive_type == 3) {
                tasks.push(("chkdsk".into(), format!("{}|scan", d.letter)));
            }
        }
        if tasks.is_empty() {
            self.toast("Tick at least one repair", false);
            return;
        }
        let n = tasks.len();
        self.open_confirm(
            format!(
                "Run {} repair step(s)? Do not unplug USB drives while it runs.",
                n
            ),
            false,
            "Start",
            PendingAction::RunRepair { tasks },
        );
    }

    pub fn trigger_single_repair(&mut self, key: &str) {
        if self.repair_running {
            self.toast("A repair is already running", true);
            return;
        }
        let target = self.rp_target.clone();
        let letter: String = target.chars().take(2).collect();
        let (tasks, confirm) = match key {
            "lnkscan" => (vec![("lnkscan".into(), target)], None),
            "lnkclean" => (
                vec![("lnkclean".into(), target.clone())],
                Some(format!("Delete virus-style shortcuts on {}?", target)),
            ),
            "unhide" => (
                vec![("unhide".into(), target.clone())],
                Some(format!(
                    "Make all hidden files/folders visible on {}?",
                    target
                )),
            ),
            "chkscan" => (vec![("chkdsk".into(), format!("{}|scan", letter))], None),
            "chkfix" => (
                vec![("chkdsk".into(), format!("{}|fix", letter))],
                Some(format!("Run Check Disk in repair mode on {}?", letter)),
            ),
            "temp" => (vec![("temp".into(), String::new())], None),
            "iconcache" => (
                vec![("iconcache".into(), String::new())],
                Some("Restart Explorer and rebuild the icon cache?".into()),
            ),
            "sfc" => (
                vec![("sfc".into(), String::new())],
                Some("Run System File Checker? It can take 10-30 minutes.".into()),
            ),
            _ => return,
        };
        if let Some(msg) = confirm {
            self.open_confirm(msg, false, "Start", PendingAction::RunRepair { tasks });
        } else {
            self.start_repair_tasks(tasks);
        }
    }

    pub fn start_repair_tasks(&mut self, tasks: Vec<(String, String)>) {
        self.repair_log.clear();
        self.repair_running = true;
        let cancel = Arc::new(AtomicBool::new(false));
        self.repair_cancel = cancel.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            repair::run_repair_tasks(tasks, cancel, tx);
        });
    }

    pub fn cancel_repair(&self) {
        self.repair_cancel.store(true, Ordering::Relaxed);
    }

    pub fn start_big_files(&mut self) {
        let Some(t) = self.active_tab() else { return };
        if t.path == "Home" || t.recycle {
            self.toast("Open a folder first", true);
            return;
        }
        let root = t.path.clone();
        self.big_files_req_id += 1;
        let req_id = self.big_files_req_id;
        self.big_files_open = true;
        self.big_files_loading = true;
        self.big_files_root = root.clone();
        self.big_files.clear();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let (files, scanned, complete) = fs_ops::find_big_files(&root);
            let _ = tx.send(BgEvent::BigFilesDone {
                req_id,
                files,
                scanned,
                complete,
            });
        });
    }

    pub fn execute_dialog_confirm(&mut self, dlg: DialogKind) {
        match dlg {
            DialogKind::Confirm { action, .. } => match action {
                PendingAction::Delete { paths, permanent } => {
                    if self.op_progress.active {
                        self.toast("An operation is already in progress", true);
                        return;
                    }
                    self.active_op_id += 1;
                    let op_id = self.active_op_id;
                    let title = if permanent {
                        "Deleting permanently..."
                    } else {
                        "Moving to Recycle Bin..."
                    }
                    .to_string();
                    self.op_progress = OpProgress {
                        active: true,
                        title: title.clone(),
                        pct: 0,
                        detail: String::new(),
                        speed_label: String::new(),
                        speed_samples: Vec::new(),
                        speed_peak: 1.0,
                        speed_is_items: false,
                    };
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.op_cancel = cancel.clone();
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let tx_p = tx.clone();
                        let title_p = title.clone();
                        let errors = fs_ops::delete_items(
                            &paths,
                            permanent,
                            cancel,
                            |pct, detail, speed_val, speed_is_items| {
                                let _ = tx_p.send(BgEvent::OpProgressUpdate {
                                    op_id,
                                    title: title_p.clone(),
                                    pct,
                                    detail,
                                    speed_val,
                                    speed_is_items,
                                });
                            },
                        );
                        let _ = tx.send(BgEvent::OpFinished {
                            op_id,
                            ok_msg: Some("Deleted".to_string()),
                            errors,
                            clear_clip: false,
                            reload_dir: true,
                        });
                    });
                }
                PendingAction::EmptyRecycleBin => {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || match fs_ops::empty_recycle_bin() {
                        Ok(()) => {
                            let _ = tx.send(BgEvent::OpFinished {
                                op_id: 0,
                                ok_msg: Some("Recycle Bin emptied".into()),
                                errors: Vec::new(),
                                clear_clip: false,
                                reload_dir: true,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BgEvent::Toast {
                                message: e,
                                is_error: true,
                            });
                        }
                    });
                }
                PendingAction::ResetSettings => {
                    self.settings = settings_io::reset_settings(self.is_low_end);
                    self.rebuild_active_view();
                    self.toast("Settings reset to defaults", false);
                }
                PendingAction::DeleteCustomTheme { name } => {
                    self.settings.custom_themes.retain(|x| x.name != name);
                    if self.settings.theme == format!("custom:{}", name) {
                        self.settings.theme = "macos-sequoia".into();
                    }
                    self.studio_open = false;
                    self.studio_editing = None;
                    self.save_settings();
                    self.toast(format!("Deleted theme: {}", name), false);
                }
                PendingAction::RunRepair { tasks } => self.start_repair_tasks(tasks),
                PendingAction::Elevate => match fs_ops::elevate_self() {
                    Ok(()) => std::process::exit(0),
                    Err(e) => self.toast(e, true),
                },
                _ => {}
            },
            DialogKind::Prompt { value, action, .. } => {
                let v = value.trim().to_string();
                match action {
                    PendingAction::CreateFolder | PendingAction::CreateFile => {
                        if v.is_empty() {
                            return;
                        }
                        let is_folder = matches!(action, PendingAction::CreateFolder);
                        if let Some(dir) = self.active_tab().map(|t| t.path.clone()) {
                            match fs_ops::create_item(&dir, is_folder, &v) {
                                Ok(new_p) => {
                                    self.pending_reveal = Some(new_p);
                                    self.load_dir(&dir);
                                }
                                Err(e) => self.toast(e, true),
                            }
                        }
                    }
                    PendingAction::Rename { old_path } => {
                        if v.is_empty() || v == base_name(&old_path) {
                            return;
                        }
                        match fs_ops::rename_item(&old_path, &v) {
                            Ok(new_p) => {
                                self.pending_reveal = Some(new_p);
                                if let Some(dir) = self.active_tab().map(|t| t.path.clone()) {
                                    self.load_dir(&dir);
                                }
                            }
                            Err(e) => self.toast(e, true),
                        }
                    }
                    PendingAction::ChangeIcon { path } => {
                        if v.is_empty() {
                            self.settings.path_icons.remove(&path);
                        } else {
                            self.settings.path_icons.insert(path, v);
                        }
                        self.save_settings();
                    }
                    PendingAction::ExportProfile => {
                        if !v.is_empty() {
                            match settings_io::export_profile_to_file(
                                &self.settings,
                                PathBuf::from(&v).as_path(),
                            ) {
                                Ok(()) => self.toast(format!("Profile exported to {}", v), false),
                                Err(e) => self.toast(e, true),
                            }
                        }
                    }
                    PendingAction::ImportProfile => {
                        if !v.is_empty() {
                            match settings_io::import_profile_from_file(PathBuf::from(&v).as_path())
                            {
                                Ok(s) => {
                                    self.settings = s;
                                    self.save_settings();
                                    self.rebuild_active_view();
                                    self.toast("Profile loaded", false);
                                }
                                Err(e) => self.toast(e, true),
                            }
                        }
                    }
                    PendingAction::PickWallpaper => {
                        if !v.is_empty() {
                            match assets_cache::encode_image_to_data_url(
                                PathBuf::from(&v).as_path(),
                                1280,
                                true,
                            ) {
                                Ok(u) => {
                                    self.settings.wallpaper = u;
                                    self.save_settings();
                                    self.toast("Wallpaper updated", false);
                                }
                                Err(e) => self.toast(e, true),
                            }
                        }
                    }
                    PendingAction::PickWwIcon { key } => {
                        if !v.is_empty() {
                            match assets_cache::encode_image_to_data_url(
                                PathBuf::from(&v).as_path(),
                                64,
                                false,
                            ) {
                                Ok(u) => {
                                    self.settings.ww_icons.insert(key, u);
                                    self.save_settings();
                                    self.toast("Icon updated", false);
                                }
                                Err(e) => self.toast(e, true),
                            }
                        }
                    }
                    PendingAction::PickExtIcon { ext } if !v.is_empty() => {
                        match assets_cache::encode_image_to_data_url(
                            PathBuf::from(&v).as_path(),
                            64,
                            false,
                        ) {
                            Ok(u) => {
                                self.settings.ext_icons.insert(ext, u);
                                self.ext_input.clear();
                                self.save_settings();
                                self.toast("Icon updated", false);
                            }
                            Err(e) => self.toast(e, true),
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn poll_bg_events(&mut self, ctx: &egui::Context) {
        let mut any = false;
        while let Ok(ev) = self.rx.try_recv() {
            any = true;
            match ev {
                BgEvent::DrivesLoaded { drives, complete } => {
                    self.drives = drives;
                    self.drives_complete = complete;
                    fs_ops::trim_working_set();
                }
                BgEvent::DirLoaded {
                    tab_id,
                    req_id,
                    path,
                    recycle,
                    result,
                } => {
                    let show_hidden = self.settings.show_hidden;
                    if let Some(t) = self
                        .tabs
                        .iter_mut()
                        .find(|x| x.id == tab_id && x.req_id == req_id)
                    {
                        t.loading = false;
                        let reveal = self.pending_reveal.take();
                        match result {
                            Ok(items) => {
                                t.path = path;
                                t.recycle = recycle;
                                t.items = items;
                                t.selected.clear();
                                t.anchor = None;
                                rebuild_tab_view(t, show_hidden);
                                if let Some(rp) = reveal {
                                    if let Some(idx) =
                                        t.view.iter().position(|f| f.path.eq_ignore_ascii_case(&rp))
                                    {
                                        t.selected.insert(t.view[idx].path.clone());
                                        t.anchor = Some(idx);
                                    }
                                }
                            }
                            Err(e) => {
                                self.toast(e, true);
                            }
                        }
                        if tab_id == self.active_tab_id {
                            self.sync_address_bar();
                        }
                    }
                }
                BgEvent::SearchDone {
                    tab_id,
                    req_id,
                    query,
                    truncated,
                    result,
                } => {
                    let show_hidden = self.settings.show_hidden;
                    if let Some(t) = self
                        .tabs
                        .iter_mut()
                        .find(|x| x.id == tab_id && x.req_id == req_id)
                    {
                        t.loading = false;
                        if let Ok(items) = result {
                            t.items = items;
                            t.search = Some(query);
                            t.selected.clear();
                            t.anchor = None;
                            rebuild_tab_view(t, show_hidden);
                        }
                    }
                    if truncated {
                        self.toast("Showing the first results only - refine your search", false);
                    }
                    self.sync_address_bar();
                }
                BgEvent::PropsDone { path, result } => {
                    if self
                        .properties
                        .as_ref()
                        .map(|p| p.path == path)
                        .unwrap_or(false)
                    {
                        match result {
                            Ok(data) => self.properties = Some(data),
                            Err(e) => {
                                self.properties = None;
                                self.toast(e, true);
                            }
                        }
                    }
                }
                BgEvent::BigFilesDone {
                    req_id,
                    files,
                    scanned,
                    complete,
                } => {
                    if self.big_files_open && req_id == self.big_files_req_id {
                        self.big_files = files;
                        self.big_files_scanned = scanned;
                        self.big_files_complete = complete;
                        self.big_files_loading = false;
                    }
                }
                BgEvent::OpProgressUpdate {
                    op_id,
                    title,
                    pct,
                    detail,
                    speed_val,
                    speed_is_items,
                } => {
                    if op_id != 0 && op_id != self.active_op_id {
                        continue;
                    }
                    self.op_progress.active = true;
                    self.op_progress.title = title;
                    self.op_progress.pct = pct;
                    self.op_progress.detail = detail;
                    self.op_progress.speed_is_items = speed_is_items;
                    if speed_val > 0.0 {
                        let v = speed_val as f32;
                        self.op_progress.speed_label = if speed_is_items {
                            format!("{:.0} items/s", speed_val.max(1.0))
                        } else {
                            format!("{}/s", fmt_size(speed_val as u64))
                        };
                        self.op_progress.speed_samples.push(v);
                        if self.op_progress.speed_samples.len() > 48 {
                            self.op_progress.speed_samples.remove(0);
                        }
                        if v > self.op_progress.speed_peak {
                            self.op_progress.speed_peak = v;
                        }
                    }
                }
                BgEvent::OpFinished {
                    op_id,
                    ok_msg,
                    errors,
                    clear_clip,
                    reload_dir,
                } => {
                    if op_id != 0 && op_id != self.active_op_id {
                        continue;
                    }
                    self.op_progress.active = false;
                    if clear_clip {
                        self.clipboard = None;
                    }
                    if !errors.is_empty() {
                        let summary = errors.into_iter().take(3).collect::<Vec<_>>().join(" | ");
                        self.toast(summary, true);
                    } else if let Some(m) = ok_msg {
                        self.toast(m, false);
                    }
                    if reload_dir {
                        self.reload();
                    }
                }
                BgEvent::RepairLogLine(line) => {
                    if self.repair_log.len() < 3000 {
                        self.repair_log.push(line);
                    }
                }
                BgEvent::RepairFinished => {
                    self.repair_running = false;
                    self.toast("Repair finished", false);
                    self.refresh_drives();
                    if self.active_tab().map(|t| t.path != "Home").unwrap_or(false) {
                        self.reload();
                    }
                }
                BgEvent::TextLoaded { path, result } => {
                    if self.text_viewer.open && self.text_viewer.path == path {
                        self.text_viewer.loading = false;
                        match result {
                            Ok((mut txt, trunc)) => {
                                if trunc {
                                    txt.push_str("\n\n... (file truncated to 1 MB)");
                                }
                                self.text_viewer.content = txt;
                                self.text_viewer.truncated = trunc;
                            }
                            Err(e) => {
                                self.text_viewer.content = format!("Could not read file: {}", e);
                            }
                        }
                    }
                }
                BgEvent::Toast { message, is_error } => self.toast(message, is_error),
                BgEvent::ShowWindow { path } => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    fs_ops::show_and_focus_own_window();
                    if let Some(p) = path {
                        if !p.is_empty() {
                            self.new_tab(&p);
                        }
                    }
                }
                BgEvent::ShellMenuDone(outcome) => match outcome {
                    crate::shell_menu::ShellMenuOutcome::None => {}
                    crate::shell_menu::ShellMenuOutcome::Cut(paths) => {
                        let set: HashSet<String> = paths.iter().cloned().collect();
                        self.clipboard = Some(ClipboardState {
                            action: ClipAction::Cut,
                            paths,
                            set,
                        });
                    }
                    crate::shell_menu::ShellMenuOutcome::Copy(paths) => {
                        let set: HashSet<String> = paths.iter().cloned().collect();
                        self.clipboard = Some(ClipboardState {
                            action: ClipAction::Copy,
                            paths,
                            set,
                        });
                    }
                    crate::shell_menu::ShellMenuOutcome::Rename => {
                        self.prompt_rename();
                    }
                    crate::shell_menu::ShellMenuOutcome::Modified => {
                        self.reload();
                    }
                },
            }
        }
        if any
            || self.op_progress.active
            || self.repair_running
            || self.big_files_loading
            || self.active_tab().map(|t| t.loading).unwrap_or(false)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = self.text_input_focused || self.editing_address;
        self.text_input_focused = false;
        if self.dialog.is_some() {
            return;
        }

        let mut esc_pressed = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                esc_pressed = true;
            }
        });
        if esc_pressed {
            if self.studio_open {
                self.studio_open = false;
                self.studio_editing = None;
                return;
            }
            if self.text_viewer.open {
                self.text_viewer.open = false;
                return;
            }
            if self.properties.is_some() {
                self.properties = None;
                return;
            }
            if self.big_files_open {
                self.big_files_open = false;
                return;
            }
            if self.settings_open {
                self.settings_open = false;
                return;
            }
        }

        if self.text_viewer.open || self.studio_open || self.repair_open || self.big_files_open {
            return;
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Sc {
            FocusAddr,
            FocusSearch,
            NewTab,
            CloseTab,
            Back,
            Fwd,
            Up,
            Reload,
            SelectAll,
            Copy,
            Cut,
            Paste,
            NewFolder,
            Rename,
            DelRecycle,
            DelPerm,
            Props,
            Open,
            Down(bool),
            UpSel(bool),
            Home(bool),
            End(bool),
        }

        let in_home = self.active_tab().map(|t| t.path == "Home").unwrap_or(true);
        let mut act: Option<Sc> = None;

        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command || i.modifiers.mac_cmd;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;

            // Global shortcuts (work even when search/address is focused)
            if ctrl && i.key_pressed(egui::Key::L) {
                act = Some(Sc::FocusAddr);
                return;
            }
            if ctrl && i.key_pressed(egui::Key::F) {
                act = Some(Sc::FocusSearch);
                return;
            }
            if ctrl && i.key_pressed(egui::Key::T) {
                act = Some(Sc::NewTab);
                return;
            }
            if ctrl && i.key_pressed(egui::Key::W) {
                act = Some(Sc::CloseTab);
                return;
            }

            if typing {
                return;
            }

            // Inspect raw egui events first because winit/egui translates Ctrl+C/X/V into Event::Copy/Cut/Paste!
            for ev in &i.events {
                match ev {
                    egui::Event::Copy if !in_home => {
                        act = Some(Sc::Copy);
                        return;
                    }
                    egui::Event::Cut if !in_home => {
                        act = Some(Sc::Cut);
                        return;
                    }
                    egui::Event::Paste(_) if !in_home => {
                        act = Some(Sc::Paste);
                        return;
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        let k_ctrl =
                            modifiers.ctrl || modifiers.command || modifiers.mac_cmd || ctrl;
                        let k_shift = modifiers.shift || shift;
                        let k_alt = modifiers.alt || alt;
                        if k_alt && *key == egui::Key::ArrowLeft {
                            act = Some(Sc::Back);
                            return;
                        }
                        if k_alt && *key == egui::Key::ArrowRight {
                            act = Some(Sc::Fwd);
                            return;
                        }
                        if k_alt && *key == egui::Key::ArrowUp {
                            act = Some(Sc::Up);
                            return;
                        }
                        if *key == egui::Key::Backspace && !k_ctrl && !k_alt {
                            act = Some(Sc::Back);
                            return;
                        }
                        if *key == egui::Key::F5 || (k_ctrl && *key == egui::Key::R) {
                            act = Some(Sc::Reload);
                            return;
                        }
                        if !in_home {
                            if k_ctrl && *key == egui::Key::A {
                                act = Some(Sc::SelectAll);
                                return;
                            }
                            if k_ctrl && *key == egui::Key::C {
                                act = Some(Sc::Copy);
                                return;
                            }
                            if k_ctrl && *key == egui::Key::X {
                                act = Some(Sc::Cut);
                                return;
                            }
                            if k_ctrl && *key == egui::Key::V {
                                act = Some(Sc::Paste);
                                return;
                            }
                            if k_ctrl && k_shift && *key == egui::Key::N {
                                act = Some(Sc::NewFolder);
                                return;
                            }
                            if *key == egui::Key::F2 {
                                act = Some(Sc::Rename);
                                return;
                            }
                            if k_ctrl && *key == egui::Key::D {
                                act = Some(Sc::DelRecycle);
                                return;
                            }
                            if *key == egui::Key::Delete {
                                act = Some(if k_shift { Sc::DelPerm } else { Sc::DelRecycle });
                                return;
                            }
                            if k_alt && *key == egui::Key::Enter {
                                act = Some(Sc::Props);
                                return;
                            }
                            if *key == egui::Key::Enter && !k_ctrl && !k_alt {
                                act = Some(Sc::Open);
                                return;
                            }
                            if *key == egui::Key::ArrowDown {
                                act = Some(Sc::Down(k_shift));
                                return;
                            }
                            if *key == egui::Key::ArrowUp {
                                act = Some(Sc::UpSel(k_shift));
                                return;
                            }
                            if *key == egui::Key::Home {
                                act = Some(Sc::Home(k_shift));
                                return;
                            }
                            if *key == egui::Key::End {
                                act = Some(Sc::End(k_shift));
                                return;
                            }
                        }
                    }
                    _ => {}
                }
            }
        });

        if let Some(sc) = act {
            match sc {
                Sc::FocusAddr => self.focus_address = true,
                Sc::FocusSearch => self.focus_search = true,
                Sc::NewTab => self.new_tab("Home"),
                Sc::CloseTab => {
                    let id = self.active_tab_id;
                    self.close_tab(id);
                }
                Sc::Back => self.go_back(),
                Sc::Fwd => self.go_fwd(),
                Sc::Up => self.go_up(),
                Sc::Reload => self.reload(),
                Sc::SelectAll => self.select_all(),
                Sc::Copy => self.set_clipboard(ClipAction::Copy),
                Sc::Cut => self.set_clipboard(ClipAction::Cut),
                Sc::Paste => self.paste_clipboard(),
                Sc::NewFolder => self.prompt_create(true),
                Sc::Rename => self.prompt_rename(),
                Sc::DelRecycle => self.confirm_delete(false),
                Sc::DelPerm => self.confirm_delete(true),
                Sc::Props => self.show_properties(),
                Sc::Open => {
                    if let Some(first) = self.selected_items().into_iter().next() {
                        self.open_item(&first);
                    }
                }
                Sc::Down(sh) => self.move_selection(1, sh),
                Sc::UpSel(sh) => self.move_selection(-1, sh),
                Sc::Home(sh) => self.select_index(0, false, sh),
                Sc::End(sh) => {
                    let last = self
                        .active_tab()
                        .map(|t| t.view.len().saturating_sub(1))
                        .unwrap_or(0);
                    self.select_index(last, false, sh);
                }
            }
        }
    }

    fn move_selection(&mut self, delta: isize, shift: bool) {
        let len = self.active_tab().map(|t| t.view.len()).unwrap_or(0);
        if len == 0 {
            return;
        }
        let cur = self
            .active_tab()
            .and_then(|t| t.anchor)
            .map(|a| a as isize)
            .unwrap_or(-1);
        let next = (cur + delta).clamp(0, (len - 1) as isize) as usize;
        self.select_index(next, false, shift);
    }

    fn apply_egui_visuals(&self, ctx: &egui::Context, theme: &ResolvedTheme) {
        let mut visuals = if theme.is_light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let hov_fill = if theme.is_light {
            crate::themes::mix(theme.bg_panel, theme.accent, 0.14)
        } else {
            crate::themes::mix(theme.bg_panel, egui::Color32::WHITE, 0.12)
        };
        let act_fill = if theme.is_light {
            crate::themes::mix(theme.bg_panel, theme.accent, 0.24)
        } else {
            crate::themes::mix(theme.bg_panel, theme.accent, 0.30)
        };
        let btn_fill = if theme.is_light {
            crate::themes::mix(theme.bg_panel, egui::Color32::BLACK, 0.05)
        } else {
            crate::themes::mix(theme.bg_panel, egui::Color32::WHITE, 0.06)
        };

        visuals.override_text_color = Some(theme.text_main);
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        let frosted_menu_bg = if theme.is_light {
            egui::Color32::from_rgba_unmultiplied(
                theme.bg_panel.r(),
                theme.bg_panel.g(),
                theme.bg_panel.b(),
                234,
            )
        } else {
            egui::Color32::from_rgba_unmultiplied(
                theme.bg_panel.r(),
                theme.bg_panel.g(),
                theme.bg_panel.b(),
                224,
            )
        };
        visuals.window_fill = frosted_menu_bg;
        visuals.window_rounding = Rounding::same(12.0);
        visuals.menu_rounding = Rounding::same(11.0);
        visuals.window_stroke = Stroke::new(
            1.0_f32,
            if theme.is_light {
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 28)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36)
            },
        );
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: egui::Vec2::new(0.0, 8.0),
            blur: 20.0,
            spread: 1.0,
            color: egui::Color32::from_rgba_unmultiplied(
                0,
                0,
                0,
                if theme.is_light { 38 } else { 115 },
            ),
        };
        visuals.selection.bg_fill = act_fill;
        visuals.selection.stroke = Stroke::new(1.0_f32, theme.accent);

        visuals.widgets.noninteractive.bg_fill = theme.bg_panel;
        visuals.widgets.noninteractive.weak_bg_fill = theme.bg_panel;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, theme.text_main);
        visuals.widgets.noninteractive.rounding = Rounding::same(7.0);

        visuals.widgets.inactive.bg_fill = btn_fill;
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, theme.text_main);
        visuals.widgets.inactive.rounding = Rounding::same(7.0);

        visuals.widgets.hovered.bg_fill = hov_fill;
        visuals.widgets.hovered.weak_bg_fill = hov_fill;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, theme.text_main);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, theme.border);
        visuals.widgets.hovered.rounding = Rounding::same(7.0);

        visuals.widgets.active.bg_fill = act_fill;
        visuals.widgets.active.weak_bg_fill = act_fill;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, theme.text_main);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, theme.accent);
        visuals.widgets.active.rounding = Rounding::same(7.0);

        visuals.widgets.open.bg_fill = hov_fill;
        visuals.widgets.open.weak_bg_fill = hov_fill;
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, theme.text_main);
        visuals.widgets.open.rounding = Rounding::same(7.0);
        visuals.text_cursor.blink = false; // Zero idle CPU even when Search/Address bar is focused!
        ctx.set_visuals(visuals);
    }

    fn status_summary_text(&self) -> String {
        match self.active_tab() {
            Some(t) if t.path == "Home" => format!("{} drives", self.drives.len()),
            Some(t) => {
                let mut l = format!("{} items", t.view.len());
                let sel: Vec<&FileEntry> = t
                    .view
                    .iter()
                    .filter(|f| t.selected.contains(&f.path))
                    .collect();
                if !sel.is_empty() {
                    let bytes: u64 = sel.iter().filter(|f| !f.is_dir).map(|f| f.size).sum();
                    l.push_str(&format!("  ·  {} selected", sel.len()));
                    if bytes > 0 {
                        l.push_str(&format!(" ({})", fmt_size(bytes)));
                    }
                }
                l
            }
            None => String::new(),
        }
    }

    fn draw_status_bar(&self, ui: &mut egui::Ui, rect: Rect, theme: &ResolvedTheme) {
        ui.painter()
            .rect_filled(rect, Rounding::ZERO, theme.bg_tabs);
        ui.painter().line_segment(
            [rect.left_top(), rect.right_top()],
            Stroke::new(1.0_f32, theme.border),
        );

        let (left, right) = match self.active_tab() {
            Some(t) if t.path == "Home" => (
                format!("{} drives", self.drives.len()),
                "File Explorer Lite".to_string(),
            ),
            Some(t) => {
                let mut l = format!("{} items", t.view.len());
                let sel: Vec<&FileEntry> = t
                    .view
                    .iter()
                    .filter(|f| t.selected.contains(&f.path))
                    .collect();
                if !sel.is_empty() {
                    let bytes: u64 = sel.iter().filter(|f| !f.is_dir).map(|f| f.size).sum();
                    l.push_str(&format!("   |   {} selected", sel.len()));
                    if bytes > 0 {
                        l.push_str(&format!(" ({})", fmt_size(bytes)));
                    }
                }
                let hidden = t.items.len().saturating_sub(t.view.len());
                let r = if hidden > 0 {
                    format!("{} hidden item(s) not shown", hidden)
                } else if let Some(c) = &self.clipboard {
                    format!(
                        "{} on clipboard ({})",
                        c.paths.len(),
                        if c.action == ClipAction::Cut {
                            "cut"
                        } else {
                            "copy"
                        }
                    )
                } else {
                    String::new()
                };
                (l, r)
            }
            None => (String::new(), String::new()),
        };

        ui.painter().text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            left,
            egui::FontId::proportional(11.5),
            theme.text_muted,
        );
        ui.painter().text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            right,
            egui::FontId::proportional(11.5),
            theme.text_muted,
        );
    }
}

impl eframe::App for FileExplorerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.force_quit = true;
            Self::stop_bg_server();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.force_quit || !self.settings.run_in_background {
                Self::stop_bg_server();
            } else {
                // Exit GUI completely (0.0% CPU, frees 100% OpenGL RAM!) and keep ONLY the ~2 MB / 0% CPU headless server!
                Self::ensure_bg_server_running();
            }
        }
        // Smart adaptive frame pacer: full 60fps during clicks/typing/scrolling/dragging,
        // calm ~32fps during passive mouse-move hovering -> slashes active CPU usage by >50%!
        let active_interaction = ctx.input(|i| {
            i.pointer.any_down()
                || i.pointer.any_pressed()
                || i.pointer.any_released()
                || i.smooth_scroll_delta.length_sq() > 0.1
                || !i.keys_down.is_empty()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Text(_)
                            | egui::Event::Key { .. }
                            | egui::Event::MouseWheel { .. }
                    )
                })
        });
        if !active_interaction && !self.op_progress.active {
            let elapsed = self.last_frame_at.elapsed();
            let min_gap = std::time::Duration::from_millis(30);
            if elapsed < min_gap {
                ctx.request_repaint_after(min_gap - elapsed);
            }
        }
        self.last_frame_at = Instant::now();
        self.poll_bg_events(ctx);

        let is_max_win = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        fs_ops::apply_rounded_window_corners(&mut self.win_rgn_size, is_max_win);
        self.handle_shortcuts(ctx);

        let preview = if self.studio_open {
            Some(&self.studio_draft)
        } else {
            None
        };
        let mut theme = resolve_theme(&self.settings, preview);
        // Build/cache crisp background (wallpaper or theme art) & frosted-glass blurred backdrop
        self.assets
            .ensure_background(ctx, &theme, &self.settings.wallpaper);
        // Adaptive Liquid Glass tint: subtly blend wallpaper ambient color into sidebar glass
        if (theme.is_liquid || theme.is_macos) && !theme.perf_mode {
            if let Some(tint) = self.assets.adaptive_tint {
                let a = theme.bg_sidebar.a();
                let base = egui::Color32::from_rgb(
                    theme.bg_sidebar.r(),
                    theme.bg_sidebar.g(),
                    theme.bg_sidebar.b(),
                );
                let blended =
                    crate::themes::mix(base, tint, if theme.is_light { 0.12 } else { 0.16 });
                theme.bg_sidebar =
                    egui::Color32::from_rgba_unmultiplied(blended.r(), blended.g(), blended.b(), a);
            }
        }
        let vis_key = format!(
            "{:?}|{:?}|{:?}|{:?}|{}|{:.1}",
            theme.bg_panel,
            theme.accent,
            theme.text_main,
            theme.border,
            theme.is_light,
            theme.radius
        );
        if self.last_visuals_key != vis_key {
            self.last_visuals_key = vis_key;
            self.apply_egui_visuals(ctx, &theme);
        }
        let sharp_tex = self.assets.bg_sharp.as_ref().map(|h| h.id());
        let blurred_tex = self.assets.bg_blurred.as_ref().map(|h| h.id());

        // Full-window background painted behind all panels
        let screen = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        background::paint_window_background(&bg_painter, screen, &theme, sharp_tex);

        // Settings slide-out drawer (right panel)
        settings_drawer::draw_settings_drawer(self, ctx, &theme);

        // Main explorer layout: genuine macOS Finder split for macOS/Liquid themes, Windows 11 Explorer for all others!
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                let macos_mode = theme.is_macos || theme.is_liquid;

                if macos_mode {
                    // === AUTHENTIC macOS 26 FINDER LAYOUT (FULL EDGE-TO-EDGE, ZERO OUTER MARGIN, MERGED BOTTOM BAR) ===
                    let main_rect = full;
                    if theme.is_glass && !theme.perf_mode && theme.blur_opacity > 0.01 {
                        if let Some(tex) = blurred_tex {
                            background::paint_rounded_backdrop_blur(
                                ui.painter(),
                                main_rect,
                                Rounding::ZERO,
                                screen,
                                tex,
                                crate::themes::with_alpha(egui::Color32::WHITE, theme.blur_opacity),
                            );
                        }
                    }
                    ui.painter()
                        .rect_filled(main_rect, Rounding::ZERO, theme.bg_content);

                    // Authentic macOS Finder full-height FLUSH sidebar (edge-to-edge top/left/bottom, crisp right hairline)
                    let side_w = self
                        .settings
                        .sidebar_w
                        .clamp(176.0, (main_rect.width() * 0.40).max(176.0));
                    let side_rect = Rect::from_min_max(
                        main_rect.min,
                        Pos2::new(main_rect.left() + side_w, main_rect.bottom()),
                    );
                    let handle_rect = Rect::from_min_max(
                        Pos2::new(side_rect.right() - 3.0, side_rect.top()),
                        Pos2::new(side_rect.right() + 4.0, side_rect.bottom()),
                    );
                    let right_pane = Rect::from_min_max(
                        Pos2::new(side_rect.right(), main_rect.top()),
                        main_rect.max,
                    );

                    sidebar::draw_sidebar(self, ui, side_rect, &theme, screen, blurred_tex, true);

                    let h_resp =
                        ui.interact(handle_rect, ui.id().with("sidebar_resize"), Sense::drag());
                    if h_resp.hovered() || h_resp.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                handle_rect.center(),
                                Vec2::new(2.0, handle_rect.height() - 16.0),
                            ),
                            Rounding::same(1.0),
                            theme.accent,
                        );
                    }
                    if h_resp.dragged() {
                        self.sidebar_dragging = true;
                        if let Some(pos) = ctx.pointer_latest_pos() {
                            self.settings.sidebar_w =
                                (pos.x - main_rect.left()).clamp(176.0, 420.0);
                        }
                    } else if self.sidebar_dragging {
                        self.sidebar_dragging = false;
                        self.save_settings();
                    }

                    // Aligned 46px macOS Finder Toolbar (horizontally level with traffic lights!)
                    let tb_rect =
                        Rect::from_min_size(right_pane.min, Vec2::new(right_pane.width(), 46.0));
                    topbar::draw_macos_finder_toolbar(
                        self,
                        ui,
                        tb_rect,
                        &theme,
                        screen,
                        blurred_tex,
                    );

                    let content_top = if self.tabs.len() > 1 {
                        let tab_strip_rect = Rect::from_min_size(
                            Pos2::new(right_pane.left() + 4.0, tb_rect.bottom()),
                            Vec2::new(right_pane.width() - 12.0, 32.0),
                        );
                        topbar::draw_macos_tabs_strip(
                            self,
                            ui,
                            tab_strip_rect,
                            &theme,
                            screen,
                            blurred_tex,
                        );
                        tab_strip_rect.bottom()
                    } else {
                        tb_rect.bottom()
                    };

                    let path_bar_h = 28.0;
                    let path_rect = Rect::from_min_max(
                        Pos2::new(
                            right_pane.left() + 4.0,
                            (right_pane.bottom() - path_bar_h - 4.0).max(content_top + 40.0),
                        ),
                        Pos2::new(right_pane.right() - 8.0, right_pane.bottom() - 4.0),
                    );
                    let inner_area = Rect::from_min_max(
                        Pos2::new(right_pane.left(), content_top),
                        Pos2::new(right_pane.right(), path_rect.top()),
                    );
                    let inner_pad = if self.active_tab().map(|t| t.path == "Home").unwrap_or(true) {
                        Vec2::new(18.0, 12.0)
                    } else {
                        Vec2::new(8.0, 6.0)
                    };
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(inner_area.shrink2(inner_pad)),
                        |ui| {
                            if self.active_tab().map(|t| t.path == "Home").unwrap_or(true) {
                                home::draw_home_dashboard(self, ui, &theme);
                            } else {
                                file_view::draw_file_view(self, ui, &theme);
                            }
                        },
                    );
                    let merged_status = self.status_summary_text();
                    topbar::draw_macos_path_bar(self, ui, path_rect, &theme, &merged_status);
                } else {
                    // === AUTHENTIC WINDOWS 11 FILE EXPLORER LAYOUT (SEAMLESS EDGE-TO-EDGE CHROME) ===
                    // Paint ONE continuous frosted-glass blur across the entire window (top tab bar, toolbar, sidebar, content, status bar - ZERO seams!)
                    if theme.is_glass && !theme.perf_mode && theme.blur_opacity > 0.01 {
                        if let Some(tex) = blurred_tex {
                            background::paint_rounded_backdrop_blur(
                                ui.painter(),
                                full,
                                Rounding::ZERO,
                                screen,
                                tex,
                                crate::themes::with_alpha(egui::Color32::WHITE, theme.blur_opacity),
                            );
                        }
                    }
                    let status_h = 24.0;
                    let body_rect = Rect::from_min_max(
                        full.min,
                        Pos2::new(
                            full.right(),
                            (full.bottom() - status_h).max(full.top() + 140.0),
                        ),
                    );
                    let status_rect =
                        Rect::from_min_max(Pos2::new(full.left(), body_rect.bottom()), full.max);

                    // Row 1: Flush Win11 Tab Titlebar
                    let tabs_rect =
                        Rect::from_min_size(body_rect.min, Vec2::new(body_rect.width(), 38.0));
                    topbar::draw_win11_tabs_row(self, ui, tabs_rect, &theme, screen, blurred_tex);

                    // Row 2: Flush Win11 Navigation & Search Toolbar
                    let nav_rect = Rect::from_min_max(
                        Pos2::new(body_rect.left(), tabs_rect.bottom()),
                        Pos2::new(body_rect.right(), tabs_rect.bottom() + 44.0),
                    );
                    ui.painter()
                        .rect_filled(nav_rect, Rounding::ZERO, theme.bg_topbar);
                    ui.painter().line_segment(
                        [
                            Pos2::new(nav_rect.left(), nav_rect.bottom()),
                            Pos2::new(nav_rect.right(), nav_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, theme.border),
                    );
                    topbar::draw_nav_toolbar(
                        self,
                        ui,
                        nav_rect,
                        &theme,
                        screen,
                        blurred_tex,
                        false,
                        false,
                    );

                    // Split Body: Flush Edge-to-Edge Sidebar + Content
                    let split_top = nav_rect.bottom();
                    let side_w = self
                        .settings
                        .sidebar_w
                        .clamp(160.0, (body_rect.width() * 0.45).max(160.0));
                    let side_rect = Rect::from_min_max(
                        Pos2::new(body_rect.left(), split_top),
                        Pos2::new(body_rect.left() + side_w, body_rect.bottom()),
                    );
                    let handle_rect = Rect::from_min_max(
                        Pos2::new(side_rect.right() - 3.0, side_rect.top()),
                        Pos2::new(side_rect.right() + 4.0, side_rect.bottom()),
                    );
                    let content_rect =
                        Rect::from_min_max(Pos2::new(side_rect.right(), split_top), body_rect.max);

                    sidebar::draw_sidebar(self, ui, side_rect, &theme, screen, blurred_tex, false);

                    // Content panel (flush edge-to-edge, zero seam against sidebar)
                    ui.painter()
                        .rect_filled(content_rect, Rounding::ZERO, theme.bg_content);
                    if theme.is_neon && !theme.perf_mode {
                        background::paint_neon_glow_rect(
                            ui.painter(),
                            content_rect.shrink(2.0),
                            Rounding::ZERO,
                            theme.accent,
                            theme.neon_glow * 0.75,
                            true,
                        );
                    }

                    let h_resp =
                        ui.interact(handle_rect, ui.id().with("sidebar_resize"), Sense::drag());
                    if h_resp.hovered() || h_resp.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                handle_rect.center(),
                                Vec2::new(2.0, handle_rect.height() - 16.0),
                            ),
                            Rounding::same(1.0),
                            theme.accent,
                        );
                    }
                    if h_resp.dragged() {
                        self.sidebar_dragging = true;
                        if let Some(pos) = ctx.pointer_latest_pos() {
                            self.settings.sidebar_w =
                                (pos.x - body_rect.left()).clamp(160.0, 450.0);
                        }
                    } else if self.sidebar_dragging {
                        self.sidebar_dragging = false;
                        self.save_settings();
                    }

                    let inner_pad = if self.active_tab().map(|t| t.path == "Home").unwrap_or(true) {
                        Vec2::new(20.0, 14.0)
                    } else {
                        Vec2::new(10.0, 6.0)
                    };
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(content_rect.shrink2(inner_pad)),
                        |ui| {
                            if self.active_tab().map(|t| t.path == "Home").unwrap_or(true) {
                                home::draw_home_dashboard(self, ui, &theme);
                            } else {
                                file_view::draw_file_view(self, ui, &theme);
                            }
                        },
                    );

                    // Status Bar (Win11 mode)
                    self.draw_status_bar(ui, status_rect, &theme);
                }
            });

        // Theme Studio & Modals / HUDs / Toasts
        settings_drawer::draw_theme_studio(self, ctx, &theme);
        modals::draw_modals_and_overlays(self, ctx, &theme);
        handle_frameless_resize(ctx);
    }
}

pub fn rebuild_tab_view(tab: &mut TabState, show_hidden: bool) {
    let mut v: Vec<FileEntry> = if show_hidden {
        tab.items.clone()
    } else {
        tab.items.iter().filter(|f| !f.is_hidden).cloned().collect()
    };

    let key = tab.sort_key;
    let dir = tab.sort_dir;
    v.sort_by(|a, b| {
        if a.is_dir != b.is_dir {
            return if a.is_dir {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let ord = match key {
            SortKey::Mtime => a.mtime_ms.cmp(&b.mtime_ms),
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Ext => a.ext.to_lowercase().cmp(&b.ext.to_lowercase()),
            SortKey::Name => std::cmp::Ordering::Equal,
        };
        let ord = if ord == std::cmp::Ordering::Equal {
            nat_cmp(&a.name, &b.name)
        } else {
            ord
        };
        if dir < 0 {
            ord.reverse()
        } else {
            ord
        }
    });
    tab.view = v;
}

/// Natural case-insensitive filename comparison (e.g. file2 < file10).
fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ia, mut ib) = (a.chars().peekable(), b.chars().peekable());
    while let (Some(&ca), Some(&cb)) = (ia.peek(), ib.peek()) {
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let mut na: u64 = 0;
            while let Some(&c) = ia.peek() {
                if let Some(d) = c.to_digit(10) {
                    na = na.saturating_mul(10).saturating_add(d as u64);
                    ia.next();
                } else {
                    break;
                }
            }
            let mut nb: u64 = 0;
            while let Some(&c) = ib.peek() {
                if let Some(d) = c.to_digit(10) {
                    nb = nb.saturating_mul(10).saturating_add(d as u64);
                    ib.next();
                } else {
                    break;
                }
            }
            let o = na.cmp(&nb);
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            if la != lb {
                return la.cmp(&lb);
            }
            ia.next();
            ib.next();
        }
    }
    ia.count().cmp(&ib.count())
}

fn handle_frameless_resize(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let r = ctx.screen_rect();
    let m = 5.0;
    let left = pos.x <= r.left() + m;
    let right = pos.x >= r.right() - m;
    let top = pos.y <= r.top() + m;
    let bottom = pos.y >= r.bottom() - m;

    use egui::ResizeDirection;
    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((rd, icon)) = dir {
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(rd));
        }
    }
}
