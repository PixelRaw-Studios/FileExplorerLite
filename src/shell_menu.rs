//! Native Windows Shell Context Menu (`IContextMenu` / `IContextMenu2` / `IContextMenu3`)
//! Displays the exact system right-click menu (WinRAR, 7-Zip, Open with, Send to, New, Properties, etc.)
//! using only core Win7 SP1+ DLLs (`shell32.dll`, `ole32.dll`, `user32.dll`).

/// Returns true only when all paths are non-empty and share the same parent directory.
#[cfg(any(windows, test))]
pub fn paths_share_parent(paths: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let norm_parent = |p: &str| -> String {
        let trimmed = p.trim_end_matches(['\\', '/']);
        match trimmed.rfind(['\\', '/']) {
            Some(i) => trimmed[..i].replace('/', "\\").to_ascii_lowercase(),
            None => String::new(),
        }
    };
    let first_par = norm_parent(&paths[0]);
    paths.iter().all(|p| norm_parent(p) == first_par)
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum ShellMenuOutcome {
    None,
    /// User executed a verb that may have modified files (Extract, Delete, New, Paste, Rename, etc.).
    Modified,
    /// User clicked Cut in the native Windows Shell menu (so UI can ghost the cut items!).
    Cut(Vec<String>),
    /// User clicked Copy in the native Windows Shell menu.
    Copy(Vec<String>),
    /// User clicked Rename in the native Windows Shell menu (fallback to in-app rename prompt).
    Rename,
}

#[cfg(windows)]
pub fn show_items_context_menu(paths: &[String], shift_held: bool) -> ShellMenuOutcome {
    win_impl::show_items_menu(paths, shift_held)
}

#[cfg(not(windows))]
pub fn show_items_context_menu(_paths: &[String], _shift_held: bool) -> ShellMenuOutcome {
    ShellMenuOutcome::None
}

#[cfg(windows)]
pub fn show_background_context_menu(dir_path: &str, shift_held: bool) -> ShellMenuOutcome {
    win_impl::show_background_menu(dir_path, shift_held)
}

#[cfg(not(windows))]
pub fn show_background_context_menu(_dir_path: &str, _shift_held: bool) -> ShellMenuOutcome {
    ShellMenuOutcome::None
}

#[cfg(windows)]
mod win_impl {
    use super::ShellMenuOutcome;
    use std::cell::Cell;
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_ISHELLFOLDER: Guid = Guid {
        data1: 0x000214E6,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ICONTEXTMENU: Guid = Guid {
        data1: 0x000214E4,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ICONTEXTMENU2: Guid = Guid {
        data1: 0x000214F4,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ICONTEXTMENU3: Guid = Guid {
        data1: 0xBCFCE0A0,
        data2: 0xEC17,
        data3: 0x11D0,
        data4: [0x8D, 0x10, 0x00, 0xA0, 0xC9, 0x0F, 0x27, 0x19],
    };

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: isize,
        h_icon: isize,
        h_cursor: isize,
        hbr_background: isize,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct CmInvokeCommandInfoEx {
        cb_size: u32,
        f_mask: u32,
        hwnd: isize,
        lp_verb: *const u8,
        lp_parameters: *const u8,
        lp_directory: *const u8,
        n_show: i32,
        dw_hot_key: u32,
        h_icon: isize,
        lp_title: *const u8,
        lp_verb_w: *const u16,
        lp_parameters_w: *const u16,
        lp_directory_w: *const u16,
        lp_title_w: *const u16,
        pt_invoke: Point,
    }

    // COM VTable layouts (standard Win32 x86_64 ABI)
    #[repr(C)]
    struct IShellFolderVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        parse_display_name: *const c_void,
        enum_objects: *const c_void,
        bind_to_object: unsafe extern "system" fn(
            *mut c_void,
            *const c_void,
            *mut c_void,
            *const Guid,
            *mut *mut c_void,
        ) -> i32,
        bind_to_storage: *const c_void,
        compare_ids: *const c_void,
        create_view_object:
            unsafe extern "system" fn(*mut c_void, isize, *const Guid, *mut *mut c_void) -> i32,
        get_attributes_of: *const c_void,
        get_ui_object_of: unsafe extern "system" fn(
            *mut c_void,
            isize,
            u32,
            *const *const c_void,
            *const Guid,
            *mut u32,
            *mut *mut c_void,
        ) -> i32,
    }

    #[repr(C)]
    struct IContextMenuVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        query_context_menu:
            unsafe extern "system" fn(*mut c_void, isize, u32, u32, u32, u32) -> i32,
        invoke_command: unsafe extern "system" fn(*mut c_void, *const CmInvokeCommandInfoEx) -> i32,
        get_command_string:
            unsafe extern "system" fn(*mut c_void, usize, u32, *mut u32, *mut u8, u32) -> i32,
        // IContextMenu2
        handle_menu_msg: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> i32,
        // IContextMenu3
        handle_menu_msg2:
            unsafe extern "system" fn(*mut c_void, u32, usize, isize, *mut isize) -> i32,
    }

    const CMF_NORMAL: u32 = 0x0000_0000;
    const CMF_EXPLORE: u32 = 0x0000_0004;
    const CMF_EXTENDEDVERBS: u32 = 0x0000_0100;
    const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
    const CMIC_MASK_PTINVOKE: u32 = 0x2000_0000;
    const GCS_VERBW: u32 = 0x0000_0004;
    const SW_SHOWNORMAL: i32 = 1;
    const TPM_LEFTALIGN: u32 = 0x0000;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_RETURNCMD: u32 = 0x0100;
    const WM_INITMENUPOPUP: u32 = 0x0117;
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_MEASUREITEM: u32 = 0x002C;
    const WM_MENUCHAR: u32 = 0x0120;
    const WM_NULL: u32 = 0x0000;

    extern "system" {
        fn OleInitialize(pv_reserved: *mut c_void) -> i32;
        fn OleUninitialize();
        fn CoTaskMemFree(pv: *mut c_void);
        fn SHParseDisplayName(
            psz_name: *const u16,
            pbc: *mut c_void,
            ppidl: *mut *mut c_void,
            sfgao_in: u32,
            psfgao_out: *mut u32,
        ) -> i32;
        fn SHBindToParent(
            pidl: *const c_void,
            riid: *const Guid,
            ppv: *mut *mut c_void,
            ppidl_last: *mut *const c_void,
        ) -> i32;
        fn SHGetDesktopFolder(ppshf: *mut *mut c_void) -> i32;
        fn ILFindLastID(pidl: *const c_void) -> *const c_void;
        fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
        fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            hwnd_parent: isize,
            h_menu: isize,
            h_instance: isize,
            lp_param: *mut c_void,
        ) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn CreatePopupMenu() -> isize;
        fn DestroyMenu(hmenu: isize) -> i32;
        fn TrackPopupMenuEx(
            hmenu: isize,
            u_flags: u32,
            x: i32,
            y: i32,
            hwnd: isize,
            lptpm: *const c_void,
        ) -> u32;
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    thread_local! {
        static ACTIVE_CM2: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
        static ACTIVE_CM3: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    }

    unsafe extern "system" fn menu_helper_wndproc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        if matches!(
            msg,
            WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR
        ) {
            let cm3 = ACTIVE_CM3.with(|c| c.get());
            if !cm3.is_null() {
                let vtbl = *(cm3 as *const *const IContextMenuVtbl);
                let mut res: isize = 0;
                if ((*vtbl).handle_menu_msg2)(cm3, msg, wparam, lparam, &mut res) == 0 {
                    return res;
                }
            }
            let cm2 = ACTIVE_CM2.with(|c| c.get());
            if !cm2.is_null() && msg != WM_MENUCHAR {
                let vtbl = *(cm2 as *const *const IContextMenuVtbl);
                if ((*vtbl).handle_menu_msg)(cm2, msg, wparam, lparam) == 0 {
                    return 0;
                }
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe fn create_helper_window() -> isize {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls: Vec<u16> = "FxLiteShellMenuHelper\0".encode_utf16().collect();
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: menu_helper_wndproc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: cls.as_ptr(),
        };
        let _ = RegisterClassW(&wc);
        CreateWindowExW(
            0,
            cls.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinst,
            std::ptr::null_mut(),
        )
    }

    unsafe fn release_com(ptr: *mut c_void) {
        if !ptr.is_null() {
            let vtbl = *(ptr as *const *const IContextMenuVtbl);
            ((*vtbl).release)(ptr);
        }
    }

    unsafe fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe fn run_context_menu(
        cm: *mut c_void,
        helper_hwnd: isize,
        dir_hint: Option<&str>,
        item_paths: &[String],
        shift_held: bool,
    ) -> ShellMenuOutcome {
        let cm_vtbl = *(cm as *const *const IContextMenuVtbl);

        // Query IContextMenu2 & IContextMenu3 so nested submenus (WinRAR, 7-Zip, Open with, Send to) work!
        let mut cm2: *mut c_void = std::ptr::null_mut();
        let mut cm3: *mut c_void = std::ptr::null_mut();
        let _ = ((*cm_vtbl).query_interface)(cm, &IID_ICONTEXTMENU3, &mut cm3);
        if cm3.is_null() {
            let _ = ((*cm_vtbl).query_interface)(cm, &IID_ICONTEXTMENU2, &mut cm2);
        }

        let hmenu = CreatePopupMenu();
        if hmenu == 0 {
            release_com(cm3);
            release_com(cm2);
            return ShellMenuOutcome::None;
        }

        let mut flags = CMF_NORMAL | CMF_EXPLORE;
        if shift_held {
            flags |= CMF_EXTENDEDVERBS;
        }
        let hr = ((*cm_vtbl).query_context_menu)(cm, hmenu, 0, 1, 0x7FFF, flags);
        if hr < 0 {
            DestroyMenu(hmenu);
            release_com(cm3);
            release_com(cm2);
            return ShellMenuOutcome::None;
        }

        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(helper_hwnd);

        ACTIVE_CM3.with(|c| c.set(cm3));
        ACTIVE_CM2.with(|c| c.set(cm2));
        let cmd = TrackPopupMenuEx(
            hmenu,
            TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pt.x,
            pt.y,
            helper_hwnd,
            std::ptr::null(),
        );
        ACTIVE_CM3.with(|c| c.set(std::ptr::null_mut()));
        ACTIVE_CM2.with(|c| c.set(std::ptr::null_mut()));
        PostMessageW(helper_hwnd, WM_NULL, 0, 0);

        let mut outcome = ShellMenuOutcome::None;
        if cmd > 0 {
            let id_offset = (cmd - 1) as usize;

            // Inspect canonical verb so we can sync Cut/Copy ghosting or Rename cleanly!
            let mut verb_buf = [0u16; 128];
            let hr_v = ((*cm_vtbl).get_command_string)(
                cm,
                id_offset,
                GCS_VERBW,
                std::ptr::null_mut(),
                verb_buf.as_mut_ptr() as *mut u8,
                verb_buf.len() as u32,
            );
            let verb = if hr_v == 0 {
                let len = verb_buf.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&verb_buf[..len]).to_ascii_lowercase()
            } else {
                String::new()
            };

            if verb == "rename" && item_paths.len() == 1 {
                outcome = ShellMenuOutcome::Rename;
            } else {
                let dir_w = dir_hint.map(|d| to_wide(d));
                let mut ici: CmInvokeCommandInfoEx = std::mem::zeroed();
                ici.cb_size = std::mem::size_of::<CmInvokeCommandInfoEx>() as u32;
                ici.f_mask = CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE;
                ici.hwnd = helper_hwnd;
                ici.lp_verb = id_offset as *const u8;
                ici.lp_verb_w = id_offset as *const u16;
                if let Some(ref dw) = dir_w {
                    ici.lp_directory_w = dw.as_ptr();
                }
                ici.n_show = SW_SHOWNORMAL;
                ici.pt_invoke = pt;

                let _ = ((*cm_vtbl).invoke_command)(cm, &ici);
                outcome = match verb.as_str() {
                    "cut" => ShellMenuOutcome::Cut(item_paths.to_vec()),
                    "copy" => ShellMenuOutcome::Copy(item_paths.to_vec()),
                    _ => ShellMenuOutcome::Modified,
                };
            }
        }

        DestroyMenu(hmenu);
        release_com(cm3);
        release_com(cm2);
        outcome
    }

    pub fn show_items_menu(paths: &[String], shift_held: bool) -> ShellMenuOutcome {
        if !super::paths_share_parent(paths) {
            return ShellMenuOutcome::None;
        }
        unsafe {
            let hr_ole = OleInitialize(std::ptr::null_mut());
            let helper = create_helper_window();
            if helper == 0 {
                if hr_ole >= 0 {
                    OleUninitialize();
                }
                return ShellMenuOutcome::None;
            }

            let mut full_pidls: Vec<*mut c_void> = Vec::with_capacity(paths.len());
            for p in paths {
                let w = to_wide(p);
                let mut pidl: *mut c_void = std::ptr::null_mut();
                if SHParseDisplayName(
                    w.as_ptr(),
                    std::ptr::null_mut(),
                    &mut pidl,
                    0,
                    std::ptr::null_mut(),
                ) == 0
                    && !pidl.is_null()
                {
                    full_pidls.push(pidl);
                }
            }

            let mut outcome = ShellMenuOutcome::None;
            if !full_pidls.is_empty() {
                let mut parent_sf: *mut c_void = std::ptr::null_mut();
                let mut first_child: *const c_void = std::ptr::null();
                if SHBindToParent(
                    full_pidls[0],
                    &IID_ISHELLFOLDER,
                    &mut parent_sf,
                    &mut first_child,
                ) == 0
                    && !parent_sf.is_null()
                {
                    let mut child_pidls: Vec<*const c_void> = Vec::with_capacity(full_pidls.len());
                    for &pidl in &full_pidls {
                        let last = ILFindLastID(pidl);
                        if !last.is_null() {
                            child_pidls.push(last);
                        }
                    }
                    let sf_vtbl = *(parent_sf as *const *const IShellFolderVtbl);
                    let mut cm: *mut c_void = std::ptr::null_mut();
                    if ((*sf_vtbl).get_ui_object_of)(
                        parent_sf,
                        helper,
                        child_pidls.len() as u32,
                        child_pidls.as_ptr(),
                        &IID_ICONTEXTMENU,
                        std::ptr::null_mut(),
                        &mut cm,
                    ) == 0
                        && !cm.is_null()
                    {
                        let parent_dir = Path::new(&paths[0])
                            .parent()
                            .map(|p| p.to_string_lossy().to_string());
                        outcome =
                            run_context_menu(cm, helper, parent_dir.as_deref(), paths, shift_held);
                        release_com(cm);
                    }
                    release_com(parent_sf);
                }
            }

            for pidl in full_pidls {
                CoTaskMemFree(pidl);
            }
            DestroyWindow(helper);
            if hr_ole >= 0 {
                OleUninitialize();
            }
            outcome
        }
    }

    pub fn show_background_menu(dir_path: &str, shift_held: bool) -> ShellMenuOutcome {
        if dir_path.is_empty() || dir_path == "Home" {
            return ShellMenuOutcome::None;
        }
        unsafe {
            let hr_ole = OleInitialize(std::ptr::null_mut());
            let helper = create_helper_window();
            if helper == 0 {
                if hr_ole >= 0 {
                    OleUninitialize();
                }
                return ShellMenuOutcome::None;
            }

            let mut outcome = ShellMenuOutcome::None;
            let w = to_wide(dir_path);
            let mut pidl: *mut c_void = std::ptr::null_mut();
            if SHParseDisplayName(
                w.as_ptr(),
                std::ptr::null_mut(),
                &mut pidl,
                0,
                std::ptr::null_mut(),
            ) == 0
                && !pidl.is_null()
            {
                let mut desktop_sf: *mut c_void = std::ptr::null_mut();
                if SHGetDesktopFolder(&mut desktop_sf) == 0 && !desktop_sf.is_null() {
                    let desk_vtbl = *(desktop_sf as *const *const IShellFolderVtbl);
                    let mut folder_sf: *mut c_void = std::ptr::null_mut();
                    if ((*desk_vtbl).bind_to_object)(
                        desktop_sf,
                        pidl,
                        std::ptr::null_mut(),
                        &IID_ISHELLFOLDER,
                        &mut folder_sf,
                    ) == 0
                        && !folder_sf.is_null()
                    {
                        let sf_vtbl = *(folder_sf as *const *const IShellFolderVtbl);
                        let mut cm: *mut c_void = std::ptr::null_mut();
                        if ((*sf_vtbl).create_view_object)(
                            folder_sf,
                            helper,
                            &IID_ICONTEXTMENU,
                            &mut cm,
                        ) == 0
                            && !cm.is_null()
                        {
                            outcome = run_context_menu(cm, helper, Some(dir_path), &[], shift_held);
                            release_com(cm);
                        }
                        release_com(folder_sf);
                    }
                    release_com(desktop_sf);
                }
                CoTaskMemFree(pidl);
            }

            DestroyWindow(helper);
            if hr_ole >= 0 {
                OleUninitialize();
            }
            outcome
        }
    }
}
