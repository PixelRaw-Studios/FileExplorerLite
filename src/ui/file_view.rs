use crate::app::FileExplorerApp;
use crate::fs_ops::{self, is_archive_ext, is_text_viewer_ext};
use crate::icons::paint_file_icon_alpha;
use crate::models::{fmt_date, fmt_size, ClipAction, FileEntry, SortKey};
use crate::themes::{with_alpha, ResolvedTheme};
use egui::{Align2, CursorIcon, FontId, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2};

#[derive(Clone)]
enum MenuAction {
    Open(FileEntry),
    OpenWith(String),
    Reveal(String, bool),
    OpenTextViewer(FileEntry),
    Terminal(String),
    PowerShell(String),
    Pin(FileEntry),
    Copy,
    Cut,
    Paste,
    CopyPath,
    Rename,
    ChangeIcon(String),
    DeleteRecycle,
    DeletePerm,
    Props,
    Restore,
    EmptyBin,
    NewFolder,
    NewFile,
    Sort(SortKey),
    SetView(&'static str),
    SelectAll,
    Reload,
    WinRarAdd(Vec<String>),
    WinRarExtract(String),
    SevenZipAdd(Vec<String>),
    SevenZipExtract(String),
    MoreWinItems(Vec<String>),
    MoreWinBg(String),
}

pub fn draw_file_view(app: &mut FileExplorerApp, ui: &mut Ui, theme: &ResolvedTheme) {
    let view_mode = app.settings.view.clone();
    let is_details = view_mode == "details";
    let ctx = ui.ctx().clone();
    let (is_recycle, is_search, loading, sort_key, sort_dir, total_items) = match app.active_tab() {
        Some(t) => (
            t.recycle,
            t.search.is_some(),
            t.loading,
            t.sort_key,
            t.sort_dir,
            t.view.len(),
        ),
        None => return,
    };

    let mut menu_act: Option<MenuAction> = None;
    let mut sort_click: Option<SortKey> = None;
    let mut click_select: Option<(usize, bool, bool)> = None;
    let mut dbl_open: Option<FileEntry> = None;
    let mut clear_sel = false;
    let mut release_text_focus = false;
    let mut item_rects: Vec<(usize, Rect)> = Vec::new();
    let mut marquee_bounds: Option<Rect> = None;
    let mut native_item_menu: Option<(Vec<String>, bool)> = None;
    let mut native_bg_menu: Option<(String, bool)> = None;
    // Modern Nilesoft-style frosted glass context menu is default; hold Shift+Right-Click for direct native Windows Shell menu!
    let shift_held = ui.input(|i| i.modifiers.shift);
    let direct_native = cfg!(windows) && !is_recycle && shift_held;

    if loading && total_items == 0 {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Loading...")
                    .size(13.5)
                    .color(theme.text_muted),
            );
        });
        return;
    }

    // Sticky Details Header
    if is_details {
        let avail_w = ui.available_width();
        let (hrect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 26.0), Sense::hover());
        ui.painter().line_segment(
            [
                Pos2::new(hrect.left(), hrect.bottom()),
                Pos2::new(hrect.right(), hrect.bottom()),
            ],
            Stroke::new(1.0_f32, theme.border),
        );

        let (w_name, w_date, w_type, w_size) = detail_col_widths(avail_w);
        let arrow = |k: SortKey| -> &'static str {
            if sort_key == k {
                if sort_dir > 0 {
                    " ^"
                } else {
                    " v"
                }
            } else {
                ""
            }
        };
        let cols = [
            (
                0.0,
                w_name,
                format!("Name{}", arrow(SortKey::Name)),
                SortKey::Name,
                Align2::LEFT_CENTER,
            ),
            (
                w_name,
                w_date,
                if is_recycle {
                    "Deleted".to_string()
                } else {
                    format!("Date modified{}", arrow(SortKey::Mtime))
                },
                SortKey::Mtime,
                Align2::LEFT_CENTER,
            ),
            (
                w_name + w_date,
                w_type,
                if is_recycle {
                    "Original location".to_string()
                } else {
                    format!("Type{}", arrow(SortKey::Ext))
                },
                SortKey::Ext,
                Align2::LEFT_CENTER,
            ),
            (
                w_name + w_date + w_type,
                w_size,
                format!("Size{}", arrow(SortKey::Size)),
                SortKey::Size,
                Align2::RIGHT_CENTER,
            ),
        ];

        for (x, w, lbl, key, align) in cols {
            let crect =
                Rect::from_min_size(Pos2::new(hrect.left() + x, hrect.top()), Vec2::new(w, 26.0));
            let resp = ui.interact(crect, ui.id().with(("sort_hdr", key as u8)), Sense::click());
            let col = if resp.hovered() {
                theme.accent
            } else {
                theme.text_muted
            };
            let tx = match align {
                Align2::RIGHT_CENTER => crect.right() - 8.0,
                _ => crect.left() + 8.0,
            };
            ui.painter().text(
                Pos2::new(tx, crect.center().y),
                align,
                lbl,
                FontId::proportional(11.5),
                col,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                sort_click = Some(key);
            }
        }
        ui.add_space(2.0);
    }

    if total_items == 0 {
        let msg = if is_search {
            "No results."
        } else if app.settings.show_hidden {
            "This folder is empty."
        } else {
            "This folder is empty (or only has hidden items)."
        };
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click());
        if resp.clicked() {
            release_text_focus = true;
        }
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 56.0),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(13.0),
            theme.text_muted,
        );
        let cur_p = app.active_tab().map(|t| t.path.clone()).unwrap_or_default();
        if direct_native {
            if resp.secondary_clicked() {
                native_bg_menu = Some((cur_p, true));
            }
        } else {
            attach_blank_menu(
                &resp,
                is_recycle,
                app.clipboard.is_some(),
                &cur_p,
                &view_mode,
                &mut menu_act,
            );
        }
    } else if is_details {
        // 1. Virtualized Details List (handles 50,000+ files on 2GB RAM with near-zero memory!)
        let row_h = theme.row_height;
        let tab_idx = app
            .tabs
            .iter()
            .position(|t| t.id == app.active_tab_id)
            .unwrap();
        let tab = &app.tabs[tab_idx];
        let assets = &mut app.assets;
        let settings = &app.settings;
        let clip_cut_set = app
            .clipboard
            .as_ref()
            .filter(|c| c.action == ClipAction::Cut)
            .map(|c| c.set.clone());
        let has_clip = app.clipboard.is_some();

        let view_rect = ui.available_rect_before_wrap();
        marquee_bounds = Some(view_rect);
        let bg_resp = ui.interact(
            view_rect,
            ui.id().with(("det_bg_ctx", tab.id)),
            Sense::click(),
        );
        if bg_resp.clicked() {
            clear_sel = true;
            release_text_focus = true;
        }
        if direct_native {
            if bg_resp.secondary_clicked() {
                native_bg_menu = Some((tab.path.clone(), true));
            }
        } else {
            attach_blank_menu(
                &bg_resp,
                is_recycle,
                has_clip,
                &tab.path,
                &view_mode,
                &mut menu_act,
            );
        }

        let scroll_resp = ScrollArea::vertical()
            .id_salt(("details_scroll", tab.id))
            .auto_shrink([false, false])
            .show_rows(ui, row_h, tab.view.len(), |ui, row_range| {
                let avail_w = ui.available_width();
                let (w_name, w_date, w_type, _w_size) = detail_col_widths(avail_w);
                let modifiers = ui.input(|i| i.modifiers);

                for idx in row_range {
                    let entry = &tab.view[idx];
                    let is_sel = tab.selected.contains(&entry.path);
                    let is_cut = clip_cut_set
                        .as_ref()
                        .map(|s| s.contains(&entry.path))
                        .unwrap_or(false);

                    let (rrect, resp) =
                        ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());

                    if is_sel {
                        ui.painter()
                            .rect_filled(rrect, Rounding::same(4.0), theme.bg_selected);
                        ui.painter().rect_stroke(
                            rrect,
                            Rounding::same(4.0),
                            Stroke::new(1.0_f32, theme.accent),
                        );
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rrect, Rounding::same(4.0), theme.bg_hover);
                    }

                    let alpha = if is_cut {
                        0.42
                    } else if entry.is_hidden {
                        0.55
                    } else {
                        1.0
                    };
                    let txt_col = with_alpha(theme.text_main, alpha);
                    let mut_col = with_alpha(theme.text_muted, alpha);

                    // Icon
                    let ic_rect = Rect::from_center_size(
                        Pos2::new(rrect.left() + 18.0, rrect.center().y),
                        Vec2::splat(18.0),
                    );
                    paint_file_icon_alpha(
                        &ctx,
                        assets,
                        ui.painter(),
                        ic_rect,
                        entry,
                        settings,
                        theme,
                        alpha,
                    );

                    // Name
                    let max_n = ((w_name - 40.0) / 7.2).max(8.0) as usize;
                    let disp_name =
                        truncate_str(&display_entry_name(entry, settings.hide_extensions), max_n);
                    let font = if theme.use_mono {
                        FontId::monospace(theme.font_size - 0.5)
                    } else {
                        FontId::proportional(theme.font_size - 0.5)
                    };
                    ui.painter().text(
                        Pos2::new(rrect.left() + 34.0, rrect.center().y),
                        Align2::LEFT_CENTER,
                        disp_name,
                        font.clone(),
                        txt_col,
                    );

                    // Date / Deleted
                    let c2 = if is_recycle {
                        entry.deleted.clone().unwrap_or_default()
                    } else {
                        fmt_date(entry.mtime_ms)
                    };
                    ui.painter().text(
                        Pos2::new(rrect.left() + w_name + 8.0, rrect.center().y),
                        Align2::LEFT_CENTER,
                        truncate_str(&c2, 18),
                        FontId::proportional(theme.font_size - 1.0),
                        mut_col,
                    );

                    // Type / Original location
                    let c3 = if is_recycle {
                        entry.origin.clone().unwrap_or_default()
                    } else {
                        entry.type_label()
                    };
                    let max_t = ((w_type - 12.0) / 7.0).max(8.0) as usize;
                    ui.painter().text(
                        Pos2::new(rrect.left() + w_name + w_date + 8.0, rrect.center().y),
                        Align2::LEFT_CENTER,
                        truncate_str(&c3, max_t),
                        FontId::proportional(theme.font_size - 1.0),
                        mut_col,
                    );

                    // Size
                    if !entry.is_dir {
                        ui.painter().text(
                            Pos2::new(rrect.right() - 8.0, rrect.center().y),
                            Align2::RIGHT_CENTER,
                            fmt_size(entry.size),
                            FontId::proportional(theme.font_size - 1.0),
                            mut_col,
                        );
                    }

                    if resp.clicked() {
                        click_select =
                            Some((idx, modifiers.ctrl || modifiers.command, modifiers.shift));
                        release_text_focus = true;
                    }
                    if resp.double_clicked() {
                        dbl_open = Some(entry.clone());
                    }
                    item_rects.push((idx, rrect));
                    let sel_paths = if is_sel && tab.selected.len() > 1 {
                        tab.view
                            .iter()
                            .filter(|f| tab.selected.contains(&f.path))
                            .map(|f| f.path.clone())
                            .collect()
                    } else {
                        vec![entry.path.clone()]
                    };
                    if resp.secondary_clicked() {
                        release_text_focus = true;
                        if !is_sel {
                            click_select = Some((idx, false, false));
                        }
                        if direct_native {
                            native_item_menu = Some((sel_paths.clone(), true));
                        }
                    }
                    if !direct_native {
                        let sel_count = if is_sel { tab.selected.len() } else { 1 };
                        attach_item_menu(
                            &resp,
                            entry,
                            sel_count,
                            &sel_paths,
                            is_recycle,
                            has_clip,
                            &mut menu_act,
                        );
                    }
                }
            });

        let rem = ui.available_rect_before_wrap();
        if rem.height() > 16.0 {
            let blank = ui.allocate_rect(rem, Sense::click());
            if blank.clicked() {
                clear_sel = true;
                release_text_focus = true;
            }
            if direct_native {
                if blank.secondary_clicked() {
                    native_bg_menu = Some((tab.path.clone(), true));
                }
            } else {
                attach_blank_menu(
                    &blank,
                    is_recycle,
                    has_clip,
                    &tab.path,
                    &view_mode,
                    &mut menu_act,
                );
            }
        }
        let _ = scroll_resp;
    } else if view_mode == "list" {
        // 2. Compact Multi-Column List View (like Windows List / macOS Compact Columns)
        let tab_idx = app
            .tabs
            .iter()
            .position(|t| t.id == app.active_tab_id)
            .unwrap();
        let tab = &app.tabs[tab_idx];
        let assets = &mut app.assets;
        let settings = &app.settings;
        let clip_cut_set = app
            .clipboard
            .as_ref()
            .filter(|c| c.action == ClipAction::Cut)
            .map(|c| c.set.clone());
        let has_clip = app.clipboard.is_some();

        let view_rect = ui.available_rect_before_wrap();
        marquee_bounds = Some(view_rect);
        let bg_resp = ui.interact(
            view_rect,
            ui.id().with(("list_bg_ctx", tab.id)),
            Sense::click(),
        );
        if bg_resp.clicked() {
            clear_sel = true;
            release_text_focus = true;
        }
        if direct_native {
            if bg_resp.secondary_clicked() {
                native_bg_menu = Some((tab.path.clone(), true));
            }
        } else {
            attach_blank_menu(
                &bg_resp,
                is_recycle,
                has_clip,
                &tab.path,
                &view_mode,
                &mut menu_act,
            );
        }

        let row_h = 26.0f32;
        let col_w = 228.0f32;
        let gap_x = 8.0f32;
        let rows_per_col = ((view_rect.height() - 18.0) / row_h).floor().max(4.0) as usize;
        let total_cols = tab.view.len().div_ceil(rows_per_col);

        ScrollArea::horizontal()
            .id_salt(("compact_list_scroll", tab.id))
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let modifiers = ui.input(|i| i.modifiers);
                let col_step = col_w + gap_x;
                let first_col =
                    ((viewport.left() / col_step).floor().max(0.0) as usize).min(total_cols);
                let last_col =
                    (((viewport.right() / col_step).ceil().max(0.0) as usize) + 1).min(total_cols);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap_x;
                    if first_col > 0 {
                        ui.add_space(first_col as f32 * col_step - gap_x);
                    }
                    for c in first_col..last_col {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            let start = c * rows_per_col;
                            let end = (start + rows_per_col).min(tab.view.len());
                            for idx in start..end {
                                let entry = &tab.view[idx];
                                let is_sel = tab.selected.contains(&entry.path);
                                let is_cut = clip_cut_set
                                    .as_ref()
                                    .map(|s| s.contains(&entry.path))
                                    .unwrap_or(false);

                                let (rrect, resp) = ui.allocate_exact_size(
                                    Vec2::new(col_w, row_h - 1.0),
                                    Sense::click(),
                                );

                                if is_sel {
                                    ui.painter().rect_filled(
                                        rrect,
                                        Rounding::same(5.0),
                                        theme.bg_selected,
                                    );
                                    ui.painter().rect_stroke(
                                        rrect,
                                        Rounding::same(5.0),
                                        Stroke::new(1.0_f32, theme.accent),
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rrect,
                                        Rounding::same(5.0),
                                        theme.bg_hover,
                                    );
                                }

                                let alpha = if is_cut {
                                    0.42
                                } else if entry.is_hidden {
                                    0.55
                                } else {
                                    1.0
                                };
                                let ic_rect = Rect::from_center_size(
                                    Pos2::new(rrect.left() + 14.0, rrect.center().y),
                                    Vec2::splat(16.0),
                                );
                                paint_file_icon_alpha(
                                    &ctx,
                                    assets,
                                    ui.painter(),
                                    ic_rect,
                                    entry,
                                    settings,
                                    theme,
                                    alpha,
                                );
                                let disp_name = truncate_str(
                                    &display_entry_name(entry, settings.hide_extensions),
                                    27,
                                );
                                ui.painter().text(
                                    Pos2::new(rrect.left() + 28.0, rrect.center().y),
                                    Align2::LEFT_CENTER,
                                    disp_name,
                                    FontId::proportional(theme.font_size - 0.8),
                                    with_alpha(theme.text_main, alpha),
                                );

                                if resp.clicked() {
                                    click_select = Some((
                                        idx,
                                        modifiers.ctrl || modifiers.command,
                                        modifiers.shift,
                                    ));
                                    release_text_focus = true;
                                }
                                if resp.double_clicked() {
                                    dbl_open = Some(entry.clone());
                                }
                                item_rects.push((idx, rrect));
                                let sel_paths = if is_sel && tab.selected.len() > 1 {
                                    tab.view
                                        .iter()
                                        .filter(|f| tab.selected.contains(&f.path))
                                        .map(|f| f.path.clone())
                                        .collect()
                                } else {
                                    vec![entry.path.clone()]
                                };
                                if resp.secondary_clicked() {
                                    release_text_focus = true;
                                    if !is_sel {
                                        click_select = Some((idx, false, false));
                                    }
                                    if direct_native {
                                        native_item_menu = Some((sel_paths.clone(), true));
                                    }
                                }
                                if !direct_native {
                                    let sel_count = if is_sel { tab.selected.len() } else { 1 };
                                    attach_item_menu(
                                        &resp,
                                        entry,
                                        sel_count,
                                        &sel_paths,
                                        is_recycle,
                                        has_clip,
                                        &mut menu_act,
                                    );
                                }
                            }
                        });
                    }
                    if last_col < total_cols {
                        ui.add_space((total_cols - last_col) as f32 * col_step - gap_x);
                    }
                });
            });
    } else if view_mode == "tiles" {
        // 3. Virtualized Tiles View (Windows Tiles / macOS Card Tiles: 36px icon left + 2-line Name & Type/Size)
        let tab_idx = app
            .tabs
            .iter()
            .position(|t| t.id == app.active_tab_id)
            .unwrap();
        let tab = &app.tabs[tab_idx];
        let assets = &mut app.assets;
        let settings = &app.settings;
        let clip_cut_set = app
            .clipboard
            .as_ref()
            .filter(|c| c.action == ClipAction::Cut)
            .map(|c| c.set.clone());
        let has_clip = app.clipboard.is_some();

        let avail_w = ui.available_width().max(240.0);
        let cell_w = 246.0f32;
        let cell_h = 56.0f32;
        let gap = 8.0f32;
        let cols = ((avail_w + gap) / (cell_w + gap)).floor().max(1.0) as usize;
        let total_rows = tab.view.len().div_ceil(cols);

        let view_rect = ui.available_rect_before_wrap();
        marquee_bounds = Some(view_rect);
        let bg_resp = ui.interact(
            view_rect,
            ui.id().with(("tiles_bg_ctx", tab.id)),
            Sense::click(),
        );
        if bg_resp.clicked() {
            clear_sel = true;
            release_text_focus = true;
        }
        if direct_native {
            if bg_resp.secondary_clicked() {
                native_bg_menu = Some((tab.path.clone(), true));
            }
        } else {
            attach_blank_menu(
                &bg_resp,
                is_recycle,
                has_clip,
                &tab.path,
                &view_mode,
                &mut menu_act,
            );
        }

        ScrollArea::vertical()
            .id_salt(("tiles_scroll", tab.id))
            .auto_shrink([false, false])
            .show_rows(ui, cell_h + gap, total_rows, |ui, row_range| {
                let modifiers = ui.input(|i| i.modifiers);
                for r in row_range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        let start = r * cols;
                        let end = (start + cols).min(tab.view.len());
                        for idx in start..end {
                            let entry = &tab.view[idx];
                            let is_sel = tab.selected.contains(&entry.path);
                            let is_cut = clip_cut_set
                                .as_ref()
                                .map(|s| s.contains(&entry.path))
                                .unwrap_or(false);

                            let (crect, resp) =
                                ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                            if is_sel {
                                ui.painter().rect_filled(
                                    crect,
                                    Rounding::same(8.0),
                                    theme.bg_selected,
                                );
                                ui.painter().rect_stroke(
                                    crect,
                                    Rounding::same(8.0),
                                    Stroke::new(1.0_f32, theme.accent),
                                );
                            } else if resp.hovered() {
                                ui.painter().rect_filled(
                                    crect,
                                    Rounding::same(8.0),
                                    theme.bg_hover,
                                );
                            }

                            let alpha = if is_cut {
                                0.42
                            } else if entry.is_hidden {
                                0.55
                            } else {
                                1.0
                            };
                            let ic_rect = Rect::from_center_size(
                                Pos2::new(crect.left() + 28.0, crect.center().y),
                                Vec2::splat(36.0),
                            );
                            paint_file_icon_alpha(
                                &ctx,
                                assets,
                                ui.painter(),
                                ic_rect,
                                entry,
                                settings,
                                theme,
                                alpha,
                            );

                            let name_lbl = truncate_str(
                                &display_entry_name(entry, settings.hide_extensions),
                                24,
                            );
                            ui.painter().text(
                                Pos2::new(crect.left() + 54.0, crect.center().y - 9.0),
                                Align2::LEFT_CENTER,
                                name_lbl,
                                FontId::proportional(12.2),
                                with_alpha(theme.text_main, alpha),
                            );
                            let sub_lbl = if entry.is_dir {
                                "File folder".to_string()
                            } else {
                                format!("{}  ·  {}", entry.type_label(), fmt_size(entry.size))
                            };
                            ui.painter().text(
                                Pos2::new(crect.left() + 54.0, crect.center().y + 9.5),
                                Align2::LEFT_CENTER,
                                truncate_str(&sub_lbl, 28),
                                FontId::proportional(10.8),
                                with_alpha(theme.text_muted, alpha),
                            );

                            if resp.clicked() {
                                click_select = Some((
                                    idx,
                                    modifiers.ctrl || modifiers.command,
                                    modifiers.shift,
                                ));
                                release_text_focus = true;
                            }
                            if resp.double_clicked() {
                                dbl_open = Some(entry.clone());
                            }
                            item_rects.push((idx, crect));
                            let sel_paths = if is_sel && tab.selected.len() > 1 {
                                tab.view
                                    .iter()
                                    .filter(|f| tab.selected.contains(&f.path))
                                    .map(|f| f.path.clone())
                                    .collect()
                            } else {
                                vec![entry.path.clone()]
                            };
                            if resp.secondary_clicked() {
                                release_text_focus = true;
                                if !is_sel {
                                    click_select = Some((idx, false, false));
                                }
                                if direct_native {
                                    native_item_menu = Some((sel_paths.clone(), true));
                                }
                            }
                            if !direct_native {
                                let sel_count = if is_sel { tab.selected.len() } else { 1 };
                                attach_item_menu(
                                    &resp,
                                    entry,
                                    sel_count,
                                    &sel_paths,
                                    is_recycle,
                                    has_clip,
                                    &mut menu_act,
                                );
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });

        let rem = ui.available_rect_before_wrap();
        if rem.height() > 16.0 {
            let blank = ui.allocate_rect(rem, Sense::click());
            if blank.clicked() {
                clear_sel = true;
                release_text_focus = true;
            }
            if direct_native {
                if blank.secondary_clicked() {
                    native_bg_menu = Some((tab.path.clone(), true));
                }
            } else {
                attach_blank_menu(
                    &blank,
                    is_recycle,
                    has_clip,
                    &tab.path,
                    &view_mode,
                    &mut menu_act,
                );
            }
        }
    } else {
        // 4. Virtualized Icon Grid View ("grid")
        let tab_idx = app
            .tabs
            .iter()
            .position(|t| t.id == app.active_tab_id)
            .unwrap();
        let tab = &app.tabs[tab_idx];
        let assets = &mut app.assets;
        let settings = &app.settings;
        let clip_cut_set = app
            .clipboard
            .as_ref()
            .filter(|c| c.action == ClipAction::Cut)
            .map(|c| c.set.clone());
        let has_clip = app.clipboard.is_some();

        let avail_w = ui.available_width().max(120.0);
        let cell_w = 114.0f32;
        let cell_h = 98.0f32;
        let gap = 10.0f32;
        let cols = ((avail_w + gap) / (cell_w + gap)).floor().max(1.0) as usize;
        let total_rows = tab.view.len().div_ceil(cols);

        let view_rect = ui.available_rect_before_wrap();
        marquee_bounds = Some(view_rect);
        let bg_resp = ui.interact(
            view_rect,
            ui.id().with(("grid_bg_ctx", tab.id)),
            Sense::click(),
        );
        if bg_resp.clicked() {
            clear_sel = true;
            release_text_focus = true;
        }
        if direct_native {
            if bg_resp.secondary_clicked() {
                native_bg_menu = Some((tab.path.clone(), true));
            }
        } else {
            attach_blank_menu(
                &bg_resp,
                is_recycle,
                has_clip,
                &tab.path,
                &view_mode,
                &mut menu_act,
            );
        }

        ScrollArea::vertical()
            .id_salt(("grid_scroll", tab.id))
            .auto_shrink([false, false])
            .show_rows(ui, cell_h + gap, total_rows, |ui, row_range| {
                let modifiers = ui.input(|i| i.modifiers);
                for r in row_range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        let start = r * cols;
                        let end = (start + cols).min(tab.view.len());
                        for idx in start..end {
                            let entry = &tab.view[idx];
                            let is_sel = tab.selected.contains(&entry.path);
                            let is_cut = clip_cut_set
                                .as_ref()
                                .map(|s| s.contains(&entry.path))
                                .unwrap_or(false);

                            let (crect, resp) =
                                ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                            if is_sel {
                                ui.painter().rect_filled(
                                    crect,
                                    Rounding::same(6.0),
                                    theme.bg_selected,
                                );
                                ui.painter().rect_stroke(
                                    crect,
                                    Rounding::same(6.0),
                                    Stroke::new(1.0_f32, theme.accent),
                                );
                            } else if resp.hovered() {
                                ui.painter().rect_filled(
                                    crect,
                                    Rounding::same(6.0),
                                    theme.bg_hover,
                                );
                            }

                            let alpha = if is_cut {
                                0.42
                            } else if entry.is_hidden {
                                0.55
                            } else {
                                1.0
                            };
                            let ic_rect = Rect::from_center_size(
                                Pos2::new(crect.center().x, crect.top() + 32.0),
                                Vec2::splat(44.0),
                            );
                            paint_file_icon_alpha(
                                &ctx,
                                assets,
                                ui.painter(),
                                ic_rect,
                                entry,
                                settings,
                                theme,
                                alpha,
                            );
                            let label = truncate_str(
                                &display_entry_name(entry, settings.hide_extensions),
                                26,
                            );
                            let galley = ui.painter().layout(
                                label,
                                FontId::proportional(11.5),
                                with_alpha(theme.text_main, alpha),
                                cell_w - 10.0,
                            );
                            let tx = crect.center().x - galley.size().x * 0.5;
                            let ty = crect.top() + 60.0;
                            ui.painter().galley(
                                Pos2::new(tx, ty),
                                galley,
                                with_alpha(theme.text_main, alpha),
                            );

                            if resp.clicked() {
                                click_select = Some((
                                    idx,
                                    modifiers.ctrl || modifiers.command,
                                    modifiers.shift,
                                ));
                                release_text_focus = true;
                            }
                            if resp.double_clicked() {
                                dbl_open = Some(entry.clone());
                            }
                            item_rects.push((idx, crect));
                            let sel_paths = if is_sel && tab.selected.len() > 1 {
                                tab.view
                                    .iter()
                                    .filter(|f| tab.selected.contains(&f.path))
                                    .map(|f| f.path.clone())
                                    .collect()
                            } else {
                                vec![entry.path.clone()]
                            };
                            if resp.secondary_clicked() {
                                release_text_focus = true;
                                if !is_sel {
                                    click_select = Some((idx, false, false));
                                }
                                if direct_native {
                                    native_item_menu = Some((sel_paths.clone(), true));
                                }
                            }
                            if !direct_native {
                                let sel_count = if is_sel { tab.selected.len() } else { 1 };
                                attach_item_menu(
                                    &resp,
                                    entry,
                                    sel_count,
                                    &sel_paths,
                                    is_recycle,
                                    has_clip,
                                    &mut menu_act,
                                );
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });

        let rem = ui.available_rect_before_wrap();
        if rem.height() > 16.0 {
            let blank = ui.allocate_rect(rem, Sense::click());
            if blank.clicked() {
                clear_sel = true;
                release_text_focus = true;
            }
            if direct_native {
                if blank.secondary_clicked() {
                    native_bg_menu = Some((tab.path.clone(), true));
                }
            } else {
                attach_blank_menu(
                    &blank,
                    is_recycle,
                    has_clip,
                    &tab.path,
                    &view_mode,
                    &mut menu_act,
                );
            }
        }
    }

    // Mouse rubber-band / marquee drag selection box (all 4 views!)
    if let Some(bounds) = marquee_bounds {
        let (prim_down, press_origin, cur_pos, ctrl_mod) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers.ctrl || i.modifiers.command,
            )
        });
        let safe_bounds = Rect::from_min_max(
            bounds.min,
            Pos2::new((bounds.right() - 14.0).max(bounds.left()), bounds.bottom()),
        );
        if prim_down {
            if let (Some(p0), Some(p1)) = (press_origin, cur_pos) {
                if app.marquee_start.is_none() && safe_bounds.contains(p0) && p0.distance(p1) >= 6.0
                {
                    app.marquee_start = Some(p0);
                    release_text_focus = true;
                    app.marquee_base_sel = if ctrl_mod {
                        app.active_tab()
                            .map(|t| t.selected.clone())
                            .unwrap_or_default()
                    } else {
                        std::collections::HashSet::new()
                    };
                }
                if let Some(start) = app.marquee_start {
                    let raw_rect = Rect::from_two_pos(start, p1);
                    let drag_rect = raw_rect.intersect(bounds);
                    if drag_rect.width() >= 2.0 && drag_rect.height() >= 2.0 {
                        let mut new_sel = app.marquee_base_sel.clone();
                        if let Some(t) = app.active_tab() {
                            for (idx, r) in &item_rects {
                                if r.intersects(drag_rect) {
                                    if let Some(entry) = t.view.get(*idx) {
                                        new_sel.insert(entry.path.clone());
                                    }
                                }
                            }
                        }
                        if let Some(t) = app.active_tab_mut() {
                            t.selected = new_sel;
                        }
                        let top_painter = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            ui.id().with("marquee_box"),
                        ));
                        top_painter.rect_filled(
                            drag_rect,
                            Rounding::same(2.0),
                            with_alpha(theme.accent, 0.22),
                        );
                        top_painter.rect_stroke(
                            drag_rect,
                            Rounding::same(2.0),
                            Stroke::new(1.2_f32, theme.accent),
                        );
                    }
                    clear_sel = false;
                    click_select = None;
                }
            }
        } else if app.marquee_start.is_some() {
            app.marquee_start = None;
            app.marquee_base_sel.clear();
            clear_sel = false;
        }
    }

    if release_text_focus {
        if let Some(fid) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(fid));
        }
        app.editing_address = false;
        app.text_input_focused = false;
    }

    // Apply collected actions
    if let Some(k) = sort_click {
        app.sort_by(k);
    }
    if clear_sel {
        if let Some(t) = app.active_tab_mut() {
            t.selected.clear();
        }
    }
    if let Some((idx, ctrl, shift)) = click_select {
        app.select_index(idx, ctrl, shift);
    }
    if let Some((paths, sh)) = native_item_menu {
        app.open_native_items_menu(paths, sh);
    } else if let Some((dir, sh)) = native_bg_menu {
        app.open_native_bg_menu(dir, sh);
    }
    if let Some(entry) = dbl_open {
        app.open_item(&entry);
    }
    if let Some(act) = menu_act {
        match act {
            MenuAction::Open(e) => app.open_item(&e),
            MenuAction::OpenWith(p) => {
                if let Err(e) = fs_ops::open_with(&p) {
                    app.toast(e, true);
                }
            }
            MenuAction::Reveal(p, sel) => {
                if let Err(e) = fs_ops::reveal_in_explorer(&p, sel) {
                    app.toast(e, true);
                }
            }
            MenuAction::OpenTextViewer(e) => app.open_text_viewer(&e),
            MenuAction::Terminal(dir) => {
                if let Err(e) = fs_ops::open_terminal(&dir) {
                    app.toast(e, true);
                }
            }
            MenuAction::Pin(e) => app.pin_folder(&e),
            MenuAction::Copy => app.set_clipboard(ClipAction::Copy),
            MenuAction::Cut => app.set_clipboard(ClipAction::Cut),
            MenuAction::Paste => app.paste_clipboard(),
            MenuAction::CopyPath => {
                let text = app
                    .selected_items()
                    .iter()
                    .map(|f| f.path.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                if !text.is_empty() {
                    ui.ctx().copy_text(text);
                    app.toast("Path copied", false);
                }
            }
            MenuAction::Rename => app.prompt_rename(),
            MenuAction::ChangeIcon(p) => app.prompt_change_icon(&p),
            MenuAction::DeleteRecycle => app.confirm_delete(false),
            MenuAction::DeletePerm => app.confirm_delete(true),
            MenuAction::Props => app.show_properties(),
            MenuAction::Restore => app.restore_selected(),
            MenuAction::EmptyBin => app.confirm_empty_bin(),
            MenuAction::NewFolder => app.prompt_create(true),
            MenuAction::NewFile => app.prompt_create(false),
            MenuAction::Sort(k) => app.sort_by(k),
            MenuAction::SetView(v) => {
                app.settings.view = v.to_string();
                app.save_settings();
            }
            MenuAction::SelectAll => app.select_all(),
            MenuAction::Reload => app.reload(),
            MenuAction::PowerShell(p) => {
                if let Err(e) = fs_ops::open_powershell(&p) {
                    app.toast(e, true);
                }
            }
            MenuAction::WinRarAdd(paths) => {
                if let Err(e) = fs_ops::run_winrar_add(&paths) {
                    app.toast(e, true);
                }
            }
            MenuAction::WinRarExtract(p) => {
                if let Err(e) = fs_ops::run_winrar_extract_here(&p) {
                    app.toast(e, true);
                }
            }
            MenuAction::SevenZipAdd(paths) => {
                if let Err(e) = fs_ops::run_7zip_add(&paths) {
                    app.toast(e, true);
                }
            }
            MenuAction::SevenZipExtract(p) => {
                if let Err(e) = fs_ops::run_7zip_extract_here(&p) {
                    app.toast(e, true);
                }
            }
            MenuAction::MoreWinItems(paths) => {
                app.open_native_items_menu(paths, true);
            }
            MenuAction::MoreWinBg(dir) => {
                app.open_native_bg_menu(dir, true);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_item_menu(
    resp: &egui::Response,
    entry: &FileEntry,
    sel_count: usize,
    sel_paths: &[String],
    is_recycle: bool,
    has_clip: bool,
    out: &mut Option<MenuAction>,
) {
    let entry_c = entry.clone();
    let paths_c = sel_paths.to_vec();
    resp.context_menu(|ui| {
        ui.set_min_width(236.0);
        ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
        if is_recycle {
            if ui.button("Restore").clicked() {
                *out = Some(MenuAction::Restore);
                ui.close_menu();
            }
            if ui.button("Delete permanently   Shift+Del").clicked() {
                *out = Some(MenuAction::DeletePerm);
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Select all   Ctrl+A").clicked() {
                *out = Some(MenuAction::SelectAll);
                ui.close_menu();
            }
            return;
        }

        let one = sel_count == 1;
        if one {
            if ui.button("Open   Enter").clicked() {
                *out = Some(MenuAction::Open(entry_c.clone()));
                ui.close_menu();
            }
            if !entry_c.is_dir
                && is_text_viewer_ext(&entry_c.ext)
                && ui.button("Open in Text Viewer").clicked()
            {
                *out = Some(MenuAction::OpenTextViewer(entry_c.clone()));
                ui.close_menu();
            }
            if ui.button("Open with...").clicked() {
                *out = Some(MenuAction::OpenWith(entry_c.path.clone()));
                ui.close_menu();
            }
            ui.separator();
        }

        if ui.button("Cut   Ctrl+X").clicked() {
            *out = Some(MenuAction::Cut);
            ui.close_menu();
        }
        if ui.button("Copy   Ctrl+C").clicked() {
            *out = Some(MenuAction::Copy);
            ui.close_menu();
        }
        if ui
            .add_enabled(has_clip, egui::Button::new("Paste   Ctrl+V"))
            .clicked()
        {
            *out = Some(MenuAction::Paste);
            ui.close_menu();
        }
        if ui.button("Copy path").clicked() {
            *out = Some(MenuAction::CopyPath);
            ui.close_menu();
        }

        // Auto-detected WinRAR & 7-Zip actions (just like Nilesoft Shell!)
        let arch = fs_ops::detect_archivers();
        if arch.winrar.is_some() || arch.seven_zip.is_some() {
            ui.separator();
            if arch.winrar.is_some() {
                ui.menu_button("WinRAR", |ui| {
                    ui.set_min_width(185.0);
                    if ui.button("Add to archive...").clicked() {
                        *out = Some(MenuAction::WinRarAdd(paths_c.clone()));
                        ui.close_menu();
                    }
                    if one
                        && !entry_c.is_dir
                        && is_archive_ext(&entry_c.ext)
                        && ui.button("Extract Here").clicked()
                    {
                        *out = Some(MenuAction::WinRarExtract(entry_c.path.clone()));
                        ui.close_menu();
                    }
                });
            }
            if arch.seven_zip.is_some() {
                ui.menu_button("7-Zip", |ui| {
                    ui.set_min_width(185.0);
                    if ui.button("Add to archive...").clicked() {
                        *out = Some(MenuAction::SevenZipAdd(paths_c.clone()));
                        ui.close_menu();
                    }
                    if one
                        && !entry_c.is_dir
                        && is_archive_ext(&entry_c.ext)
                        && ui.button("Extract Here").clicked()
                    {
                        *out = Some(MenuAction::SevenZipExtract(entry_c.path.clone()));
                        ui.close_menu();
                    }
                });
            }
        }

        ui.separator();
        if one && ui.button("Rename   F2").clicked() {
            *out = Some(MenuAction::Rename);
            ui.close_menu();
        }
        if ui.button("Move to Recycle Bin   Ctrl+D").clicked() {
            *out = Some(MenuAction::DeleteRecycle);
            ui.close_menu();
        }
        if ui.button("Delete permanently   Shift+Del").clicked() {
            *out = Some(MenuAction::DeletePerm);
            ui.close_menu();
        }

        if one {
            ui.separator();
            if entry_c.is_dir {
                if ui.button("Pin to Quick Access").clicked() {
                    *out = Some(MenuAction::Pin(entry_c.clone()));
                    ui.close_menu();
                }
                if ui.button("Open in Command Prompt").clicked() {
                    *out = Some(MenuAction::Terminal(entry_c.path.clone()));
                    ui.close_menu();
                }
                if ui.button("Open in PowerShell").clicked() {
                    *out = Some(MenuAction::PowerShell(entry_c.path.clone()));
                    ui.close_menu();
                }
            }
            if ui.button("Show in Windows Explorer").clicked() {
                *out = Some(MenuAction::Reveal(entry_c.path.clone(), true));
                ui.close_menu();
            }
            if ui.button("Change icon...").clicked() {
                *out = Some(MenuAction::ChangeIcon(entry_c.path.clone()));
                ui.close_menu();
            }
            if ui.button("Properties   Alt+Enter").clicked() {
                *out = Some(MenuAction::Props);
                ui.close_menu();
            }
        }
        if cfg!(windows) {
            ui.separator();
            if ui.button("More Windows options...").clicked() {
                *out = Some(MenuAction::MoreWinItems(paths_c.clone()));
                ui.close_menu();
            }
        }
    });
}

fn attach_blank_menu(
    resp: &egui::Response,
    is_recycle: bool,
    has_clip: bool,
    cur_dir: &str,
    cur_view: &str,
    out: &mut Option<MenuAction>,
) {
    let dir_c = cur_dir.to_string();
    let cur_v = cur_view.to_string();
    resp.context_menu(|ui| {
        ui.set_min_width(232.0);
        ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
        if is_recycle {
            if ui.button("Empty Recycle Bin").clicked() {
                *out = Some(MenuAction::EmptyBin);
                ui.close_menu();
            }
            if ui.button("Select all   Ctrl+A").clicked() {
                *out = Some(MenuAction::SelectAll);
                ui.close_menu();
            }
            if ui.button("Refresh   F5").clicked() {
                *out = Some(MenuAction::Reload);
                ui.close_menu();
            }
            return;
        }

        ui.menu_button("View", |ui| {
            ui.set_min_width(155.0);
            let opts = [
                ("grid", "Icons"),
                ("details", "Details"),
                ("list", "List"),
                ("tiles", "Tiles"),
            ];
            for (k, lbl) in opts {
                let mark = if cur_v == k {
                    format!("●  {}", lbl)
                } else {
                    format!("    {}", lbl)
                };
                if ui.button(mark).clicked() {
                    *out = Some(MenuAction::SetView(k));
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Sort by", |ui| {
            ui.set_min_width(155.0);
            if ui.button("Name").clicked() {
                *out = Some(MenuAction::Sort(SortKey::Name));
                ui.close_menu();
            }
            if ui.button("Date modified").clicked() {
                *out = Some(MenuAction::Sort(SortKey::Mtime));
                ui.close_menu();
            }
            if ui.button("Type").clicked() {
                *out = Some(MenuAction::Sort(SortKey::Ext));
                ui.close_menu();
            }
            if ui.button("Size").clicked() {
                *out = Some(MenuAction::Sort(SortKey::Size));
                ui.close_menu();
            }
        });
        if ui.button("Refresh   F5").clicked() {
            *out = Some(MenuAction::Reload);
            ui.close_menu();
        }
        ui.separator();
        if ui
            .add_enabled(has_clip, egui::Button::new("Paste   Ctrl+V"))
            .clicked()
        {
            *out = Some(MenuAction::Paste);
            ui.close_menu();
        }
        if ui.button("Select all   Ctrl+A").clicked() {
            *out = Some(MenuAction::SelectAll);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("New folder   Ctrl+Shift+N").clicked() {
            *out = Some(MenuAction::NewFolder);
            ui.close_menu();
        }
        if ui.button("New text document").clicked() {
            *out = Some(MenuAction::NewFile);
            ui.close_menu();
        }
        if !dir_c.is_empty() && dir_c != "Home" {
            ui.separator();
            if ui.button("Open in Command Prompt").clicked() {
                *out = Some(MenuAction::Terminal(dir_c.clone()));
                ui.close_menu();
            }
            if ui.button("Open in PowerShell").clicked() {
                *out = Some(MenuAction::PowerShell(dir_c.clone()));
                ui.close_menu();
            }
            if cfg!(windows) {
                ui.separator();
                if ui.button("More Windows options...").clicked() {
                    *out = Some(MenuAction::MoreWinBg(dir_c.clone()));
                    ui.close_menu();
                }
            }
        }
    });
}

fn display_entry_name(entry: &FileEntry, hide_extensions: bool) -> String {
    if !hide_extensions || entry.is_dir || entry.ext.is_empty() {
        return entry.name.clone();
    }
    if let Some(dot) = entry.name.rfind('.') {
        if dot > 0 {
            return entry.name[..dot].to_string();
        }
    }
    entry.name.clone()
}

fn detail_col_widths(total: f32) -> (f32, f32, f32, f32) {
    let w_size = 90.0f32;
    let w_type = 135.0f32;
    let w_date = 140.0f32;
    let w_name = (total - w_size - w_type - w_date).max(160.0);
    (w_name, w_date, w_type, w_size)
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        format!(
            "{}...",
            s.chars()
                .take(max_chars.saturating_sub(3))
                .collect::<String>()
        )
    }
}
