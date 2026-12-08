use crate::app::FileExplorerApp;
use crate::icons::{paint_glyph, paint_home_icon};
use crate::models::PendingAction;
use crate::themes::{
    find_builtin, parse_hex, to_hex, ResolvedTheme, BUILTIN_THEMES, FONT_NAMES, HOME_STYLES,
    ICON_SETS, WW_KEYS,
};
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2,
};

pub fn draw_settings_drawer(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    let slide_t = if theme.perf_mode {
        if app.settings_open {
            1.0
        } else {
            0.0
        }
    } else {
        ctx.animate_bool_with_time(
            egui::Id::new("settings_drawer_slide"),
            app.settings_open,
            0.18,
        )
    };
    if slide_t <= 0.01 {
        return;
    }
    let drawer_w = (356.0 * slide_t).max(16.0);

    let mut changed = false;
    let mut open_studio_new = false;
    let mut open_studio_edit = false;
    let mut want_repair = false;
    let mut want_reset = false;
    let mut want_export = false;
    let mut want_import = false;
    let mut want_close = false;
    let mut toggle_startup: Option<bool> = None;
    let mut toggle_default_exp: Option<bool> = None;
    let mut want_pick_wall = false;
    let mut want_clear_wall = false;
    let mut want_pick_ww: Option<String> = None;
    let mut want_pick_ext: Option<String> = None;

    egui::SidePanel::right("settings_drawer_panel")
        .resizable(false)
        .exact_width(drawer_w)
        .frame(
            egui::Frame::none()
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .inner_margin(egui::Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new("Settings")
                            .size(15.5)
                            .strong()
                            .color(theme.text_main),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (cr, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(cr, Rounding::same(13.0), theme.bg_hover);
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let c = cr.center();
                        let st = Stroke::new(1.6_f32, theme.text_main);
                        ui.painter().line_segment(
                            [
                                Pos2::new(c.x - 4.5, c.y - 4.5),
                                Pos2::new(c.x + 4.5, c.y + 4.5),
                            ],
                            st,
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(c.x + 4.5, c.y - 4.5),
                                Pos2::new(c.x - 4.5, c.y + 4.5),
                            ],
                            st,
                        );
                        if resp.on_hover_text("Close Settings").clicked() {
                            want_close = true;
                        }
                    });
                },
            );
            ui.separator();

            ScrollArea::vertical()
                .id_salt("settings_drawer_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;

                    // Profile Export / Import
                    ui.horizontal(|ui| {
                        let bw = (ui.available_width() - 8.0) * 0.5;
                        if ui
                            .add_sized([bw, 28.0], egui::Button::new("Export profile"))
                            .clicked()
                        {
                            want_export = true;
                        }
                        if ui
                            .add_sized([bw, 28.0], egui::Button::new("Load profile"))
                            .clicked()
                        {
                            want_import = true;
                        }
                    });

                    // Theme Grid (25 built-in + custom)
                    sub_label(ui, "THEME (* = glass)", theme);
                    let mut all_themes: Vec<(String, String, Color32, Color32, Color32, bool)> =
                        BUILTIN_THEMES
                            .iter()
                            .map(|t| {
                                (
                                    t.id.to_string(),
                                    if t.glass {
                                        format!("{} *", t.label)
                                    } else {
                                        t.label.to_string()
                                    },
                                    parse_hex(t.g1).unwrap_or(Color32::DARK_GRAY),
                                    parse_hex(t.g2).unwrap_or(Color32::BLACK),
                                    parse_hex(t.accent).unwrap_or(Color32::LIGHT_BLUE),
                                    false,
                                )
                            })
                            .collect();
                    for ct in &app.settings.custom_themes {
                        all_themes.push((
                            format!("custom:{}", ct.name),
                            format!("{} (custom)", ct.name),
                            parse_hex(&ct.g1).unwrap_or(Color32::DARK_GRAY),
                            parse_hex(&ct.g2).unwrap_or(Color32::BLACK),
                            parse_hex(&ct.accent).unwrap_or(Color32::LIGHT_BLUE),
                            true,
                        ));
                    }

                    let cell_w = ((ui.available_width() - 12.0) / 3.0).max(80.0);
                    for chunk in all_themes.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (id, lbl, g1, g2, acc, _) in chunk {
                                let is_act = app.settings.theme == *id;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(cell_w, 56.0), Sense::click());
                                ui.painter()
                                    .rect_filled(rect, Rounding::same(7.0), theme.bg_tile);
                                let sw = Rect::from_min_size(rect.min, Vec2::new(cell_w, 34.0));
                                ui.painter().rect_filled(
                                    sw,
                                    Rounding {
                                        nw: 7.0,
                                        ne: 7.0,
                                        sw: 0.0,
                                        se: 0.0,
                                    },
                                    *g1,
                                );
                                let sw2 =
                                    Rect::from_min_max(Pos2::new(sw.center().x, sw.top()), sw.max);
                                ui.painter().rect_filled(
                                    sw2,
                                    Rounding {
                                        nw: 0.0,
                                        ne: 7.0,
                                        sw: 0.0,
                                        se: 0.0,
                                    },
                                    *g2,
                                );
                                ui.painter().circle_filled(
                                    Pos2::new(sw.right() - 11.0, sw.bottom() - 10.0),
                                    6.0,
                                    *acc,
                                );
                                ui.painter().circle_stroke(
                                    Pos2::new(sw.right() - 11.0, sw.bottom() - 10.0),
                                    6.0,
                                    Stroke::new(1.5_f32, Color32::WHITE),
                                );
                                ui.painter().text(
                                    Pos2::new(rect.left() + 5.0, rect.bottom() - 11.0),
                                    Align2::LEFT_CENTER,
                                    lbl.chars().take(13).collect::<String>(),
                                    FontId::proportional(10.5),
                                    theme.text_main,
                                );
                                let bcol = if is_act {
                                    theme.accent
                                } else if resp.hovered() {
                                    theme.text_muted
                                } else {
                                    theme.border
                                };
                                ui.painter().rect_stroke(
                                    rect,
                                    Rounding::same(7.0),
                                    Stroke::new(if is_act { 2.0 } else { 1.0_f32 }, bcol),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    app.settings.theme = id.clone();
                                    changed = true;
                                }
                            }
                        });
                    }

                    ui.horizontal(|ui| {
                        let bw = (ui.available_width() - 8.0) * 0.5;
                        if ui
                            .add_sized([bw, 26.0], egui::Button::new("+ New custom theme"))
                            .clicked()
                        {
                            open_studio_new = true;
                        }
                        if ui
                            .add_sized([bw, 26.0], egui::Button::new("Edit current theme..."))
                            .clicked()
                        {
                            open_studio_edit = true;
                        }
                    });

                    ui.separator();

                    // Performance, Startup, Transparency, View
                    if ui
                        .checkbox(&mut app.settings.perf, "Reduce effects (faster on old PCs)")
                        .changed()
                    {
                        changed = true;
                    }
                    let mut st_flag = app.settings.startup;
                    if ui
                        .checkbox(&mut st_flag, "Start background server on Windows boot")
                        .changed()
                    {
                        toggle_startup = Some(st_flag);
                    }
                    if ui
                        .checkbox(
                            &mut app.settings.run_in_background,
                            "Keep 0% CPU background server on close (fast open)",
                        )
                        .changed()
                    {
                        if app.settings.run_in_background {
                            FileExplorerApp::ensure_bg_server_running();
                        } else {
                            FileExplorerApp::stop_bg_server();
                        }
                        changed = true;
                    }
                    let mut def_flag = app.is_default_explorer;
                    if ui
                        .checkbox(&mut def_flag, "Set as default file explorer (reversible)")
                        .changed()
                    {
                        toggle_default_exp = Some(def_flag);
                    }
                    if app.settings.run_in_background
                        && ui
                            .small_button("Quit background server completely (Ctrl+Q)")
                            .clicked()
                    {
                        app.force_quit = true;
                        FileExplorerApp::stop_bg_server();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui
                        .checkbox(&mut app.settings.panel_auto, "Use theme transparency")
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Window transparency")
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if ui
                            .add(
                                egui::Slider::new(&mut app.settings.panel_a, 0.12..=1.0)
                                    .step_by(0.02),
                            )
                            .changed()
                        {
                            app.settings.panel_auto = false;
                            changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Backdrop blur")
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if ui
                            .selectable_label(app.settings.blur_enabled, "Blur")
                            .clicked()
                            && !app.settings.blur_enabled
                        {
                            app.settings.blur_enabled = true;
                            changed = true;
                        }
                        if ui
                            .selectable_label(!app.settings.blur_enabled, "No Blur")
                            .clicked()
                            && app.settings.blur_enabled
                        {
                            app.settings.blur_enabled = false;
                            changed = true;
                        }
                    });
                    if app.settings.blur_enabled {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Blur opacity")
                                    .size(11.5)
                                    .color(theme.text_muted),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut app.settings.blur_opacity, 0.0..=1.0)
                                        .step_by(0.02),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Card opacity")
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if ui
                            .add(
                                egui::Slider::new(&mut app.settings.card_opacity, 0.0..=1.0)
                                    .step_by(0.02),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Card blur")
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if ui
                            .add(
                                egui::Slider::new(&mut app.settings.card_blur, 0.0..=1.0)
                                    .step_by(0.02),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    if ui
                        .checkbox(&mut app.settings.show_hidden, "Show hidden files & folders")
                        .changed()
                    {
                        changed = true;
                        app.rebuild_active_view();
                    }
                    if ui
                        .checkbox(&mut app.settings.hide_extensions, "Hide file extensions")
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut app.settings.use_shell_icons,
                            "Use Windows Explorer icons (EXE, ZIP, PDF...)",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Default view")
                                .size(12.0)
                                .color(theme.text_muted),
                        );
                        let cur_v_lbl = match app.settings.view.as_str() {
                            "grid" => "Icons",
                            "list" => "List (compact)",
                            "tiles" => "Tiles",
                            _ => "Details (fast)",
                        };
                        egui::ComboBox::from_id_salt("cfg_default_view")
                            .selected_text(cur_v_lbl)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(
                                        &mut app.settings.view,
                                        "details".into(),
                                        "Details (fast)",
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .selectable_value(
                                        &mut app.settings.view,
                                        "grid".into(),
                                        "Icons",
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .selectable_value(
                                        &mut app.settings.view,
                                        "list".into(),
                                        "List (compact)",
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .selectable_value(
                                        &mut app.settings.view,
                                        "tiles".into(),
                                        "Tiles",
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Neon glow")
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if ui
                            .add(
                                egui::Slider::new(&mut app.settings.neon, 0.20..=1.0).step_by(0.05),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });

                    // Wallpaper (Background Image)
                    sub_label(ui, "BACKGROUND IMAGE (WALLPAPER)", theme);
                    ui.horizontal(|ui| {
                        let mut wp_disp = if app.settings.wallpaper.starts_with("data:") {
                            "(custom image set)".to_string()
                        } else {
                            app.settings.wallpaper.clone()
                        };
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut wp_disp)
                                .desired_width(175.0)
                                .hint_text("Image file path..."),
                        );
                        if r.changed() && !wp_disp.starts_with("(custom") {
                            app.settings.wallpaper = wp_disp.trim().to_string();
                            changed = true;
                        }
                        if ui.small_button("Image...").clicked() {
                            want_pick_wall = true;
                        }
                        if ui.small_button("Clear").clicked() {
                            want_clear_wall = true;
                        }
                    });

                    if ui
                        .checkbox(&mut app.settings.font_auto, "Use theme text color")
                        .changed()
                    {
                        changed = true;
                    }
                    if !app.settings.font_auto
                        && color_row(ui, "Custom text color", &mut app.settings.font_color, theme)
                    {
                        changed = true;
                    }

                    ui.separator();

                    // 20 Icon Colour Sets + Custom
                    sub_label(ui, "ICON COLOURS (20 SETS + CUSTOM)", theme);
                    for chunk in ICON_SETS.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (key, lbl, p_hex, f_hex) in chunk {
                                let is_act = app.settings.icon_theme == *key;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(cell_w, 50.0), Sense::click());
                                ui.painter()
                                    .rect_filled(rect, Rounding::same(6.0), theme.bg_tile);
                                let pcol = if *key == "custom" {
                                    parse_hex(&app.settings.icon_custom.primary)
                                        .unwrap_or(theme.accent)
                                } else if *key == "accent" {
                                    theme.accent
                                } else {
                                    parse_hex(p_hex).unwrap_or(theme.text_main)
                                };
                                let fcol = if *key == "custom" {
                                    parse_hex(&app.settings.icon_custom.folder)
                                        .unwrap_or(theme.folder_color)
                                } else if *key == "accent" {
                                    theme.accent
                                } else {
                                    parse_hex(f_hex).unwrap_or(theme.text_main)
                                };
                                paint_glyph(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        Pos2::new(rect.center().x - 12.0, rect.top() + 18.0),
                                        Vec2::splat(18.0),
                                    ),
                                    "folder",
                                    fcol,
                                    1.5,
                                );
                                paint_glyph(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        Pos2::new(rect.center().x + 12.0, rect.top() + 18.0),
                                        Vec2::splat(18.0),
                                    ),
                                    "documents",
                                    pcol,
                                    1.5,
                                );
                                ui.painter().text(
                                    Pos2::new(rect.center().x, rect.bottom() - 10.0),
                                    Align2::CENTER_CENTER,
                                    lbl.chars().take(12).collect::<String>(),
                                    FontId::proportional(10.0),
                                    theme.text_main,
                                );
                                let bcol = if is_act { theme.accent } else { theme.border };
                                ui.painter().rect_stroke(
                                    rect,
                                    Rounding::same(6.0),
                                    Stroke::new(if is_act { 2.0 } else { 1.0_f32 }, bcol),
                                );
                                if resp.clicked() {
                                    app.settings.icon_theme = key.to_string();
                                    changed = true;
                                }
                            }
                        });
                    }
                    if app.settings.icon_theme == "custom" {
                        if color_row(
                            ui,
                            "Main icon color",
                            &mut app.settings.icon_custom.primary,
                            theme,
                        ) {
                            changed = true;
                        }
                        if color_row(
                            ui,
                            "Folder icon color",
                            &mut app.settings.icon_custom.folder,
                            theme,
                        ) {
                            changed = true;
                        }
                    }

                    ui.separator();

                    // 20 Home Tab Icon Styles
                    sub_label(ui, "HOME TAB ICON STYLE (20 STYLES)", theme);
                    for chunk in HOME_STYLES.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (key, lbl) in chunk {
                                let is_act = app.settings.home_style == *key;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(cell_w, 60.0), Sense::click());
                                ui.painter()
                                    .rect_filled(rect, Rounding::same(6.0), theme.bg_tile);
                                let ic = Rect::from_center_size(
                                    Pos2::new(rect.center().x, rect.top() + 24.0),
                                    Vec2::splat(30.0),
                                );
                                paint_home_icon(
                                    ctx,
                                    &mut app.assets,
                                    ui.painter(),
                                    ic,
                                    "downloads",
                                    key,
                                    &app.settings,
                                    theme,
                                );
                                ui.painter().text(
                                    Pos2::new(rect.center().x, rect.bottom() - 10.0),
                                    Align2::CENTER_CENTER,
                                    lbl.chars().take(12).collect::<String>(),
                                    FontId::proportional(10.0),
                                    theme.text_main,
                                );
                                let bcol = if is_act { theme.accent } else { theme.border };
                                ui.painter().rect_stroke(
                                    rect,
                                    Rounding::same(6.0),
                                    Stroke::new(if is_act { 2.0 } else { 1.0_f32 }, bcol),
                                );
                                if resp.clicked() {
                                    app.settings.home_style = key.to_string();
                                    changed = true;
                                }
                            }
                        });
                    }

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Home icon colours")
                                .size(12.0)
                                .color(theme.text_muted),
                        );
                        egui::ComboBox::from_id_salt("cfg_home_col_mode")
                            .selected_text(match app.settings.home_color_mode.as_str() {
                                "accent" => "Theme accent",
                                "custom" => "One custom colour",
                                _ => "Each folder its own",
                            })
                            .show_ui(ui, |ui| {
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_color_mode,
                                        "each".into(),
                                        "Each folder its own",
                                    )
                                    .changed();
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_color_mode,
                                        "accent".into(),
                                        "Theme accent",
                                    )
                                    .changed();
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_color_mode,
                                        "custom".into(),
                                        "One custom colour",
                                    )
                                    .changed();
                            });
                    });
                    if app.settings.home_color_mode == "custom"
                        && color_row(ui, "Custom home color", &mut app.settings.home_color, theme)
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Home icon size")
                                .size(12.0)
                                .color(theme.text_muted),
                        );
                        egui::ComboBox::from_id_salt("cfg_home_size")
                            .selected_text(&app.settings.home_size)
                            .show_ui(ui, |ui| {
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_size,
                                        "small".into(),
                                        "small",
                                    )
                                    .changed();
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_size,
                                        "normal".into(),
                                        "normal",
                                    )
                                    .changed();
                                changed |= ui
                                    .selectable_value(
                                        &mut app.settings.home_size,
                                        "large".into(),
                                        "large",
                                    )
                                    .changed();
                            });
                    });

                    ui.separator();

                    // Icon Overrides (Worldwide & File Extensions: #hex color OR custom image)
                    sub_label(ui, "ICON OVERRIDES (#HEX OR IMAGE)", theme);
                    for (k, lbl) in WW_KEYS {
                        let raw = app.settings.ww_icons.get(*k).cloned().unwrap_or_default();
                        let mut disp = if raw.starts_with("data:") {
                            "(image set)".to_string()
                        } else {
                            raw
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(*lbl).size(11.5).color(theme.text_muted));
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut disp)
                                    .desired_width(86.0)
                                    .hint_text("#hex / path"),
                            );
                            if r.changed() && !disp.starts_with("(image") {
                                if disp.trim().is_empty() {
                                    app.settings.ww_icons.remove(*k);
                                } else {
                                    app.settings
                                        .ww_icons
                                        .insert(k.to_string(), disp.trim().to_string());
                                }
                                changed = true;
                            }
                            if ui.small_button("Image").clicked() {
                                want_pick_ww = Some(k.to_string());
                            }
                            if ui.small_button("Clear").clicked() {
                                app.settings.ww_icons.remove(*k);
                                changed = true;
                            }
                        });
                    }

                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Custom file extension icon (#hex or image)")
                            .size(11.5)
                            .color(theme.text_muted),
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.ext_input)
                                .desired_width(56.0)
                                .hint_text("docx"),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut app.ext_color_input)
                                .desired_width(82.0)
                                .hint_text("#2b579a"),
                        );
                        if ui.small_button("Add").clicked() {
                            let e = app.ext_input.trim().trim_start_matches('.').to_lowercase();
                            let c = app.ext_color_input.trim().to_string();
                            if !e.is_empty() && !c.is_empty() {
                                app.settings.ext_icons.insert(e.clone(), c);
                                app.ext_input.clear();
                                app.ext_color_input.clear();
                                changed = true;
                            }
                        }
                        if ui.small_button("Image...").clicked() {
                            let e = app.ext_input.trim().trim_start_matches('.').to_lowercase();
                            if !e.is_empty() {
                                want_pick_ext = Some(e);
                            }
                        }
                    });
                    let mut del_ext: Option<String> = None;
                    let mut ext_keys: Vec<String> =
                        app.settings.ext_icons.keys().cloned().collect();
                    ext_keys.sort();
                    for k in ext_keys {
                        let v = app.settings.ext_icons.get(&k).cloned().unwrap_or_default();
                        let v_lbl = if v.starts_with("data:") {
                            "image".to_string()
                        } else {
                            v
                        };
                        ui.horizontal(|ui| {
                            ui.label(format!(".{}  ({})", k, v_lbl));
                            if ui.small_button("Remove").clicked() {
                                del_ext = Some(k);
                            }
                        });
                    }
                    if let Some(k) = del_ext {
                        app.settings.ext_icons.remove(&k);
                        changed = true;
                    }

                    ui.separator();
                    let full_w = ui.available_width();
                    if ui
                        .add_sized([full_w, 28.0], egui::Button::new("Open Repair & Tools"))
                        .clicked()
                    {
                        want_repair = true;
                    }
                    if ui
                        .add_sized(
                            [full_w, 28.0],
                            egui::Button::new(
                                egui::RichText::new("Reset all settings").color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(196, 43, 28)),
                        )
                        .clicked()
                    {
                        want_reset = true;
                    }
                    if ui
                        .add_sized(
                            [full_w, 30.0],
                            egui::Button::new(egui::RichText::new("Close").color(theme.on_accent))
                                .fill(theme.accent),
                        )
                        .clicked()
                    {
                        want_close = true;
                    }
                });
        });

    if changed {
        app.save_settings();
    }
    if let Some(en) = toggle_default_exp {
        match crate::fs_ops::set_default_explorer(en) {
            Ok(()) => {
                app.is_default_explorer = en;
                app.toast(
                    if en {
                        "Set as default file explorer (uncheck anytime to restore Windows Explorer)"
                    } else {
                        "Restored Windows Explorer as default"
                    },
                    false,
                );
            }
            Err(e) => app.toast(e, true),
        }
    }
    if let Some(en) = toggle_startup {
        match crate::fs_ops::set_startup_enabled(en) {
            Ok(()) => {
                app.settings.startup = en;
                app.save_settings();
                app.toast(
                    if en {
                        "Enabled Windows startup"
                    } else {
                        "Disabled Windows startup"
                    },
                    false,
                );
            }
            Err(e) => app.toast(e, true),
        }
    }
    if open_studio_new {
        app.open_theme_studio(false);
    }
    if open_studio_edit {
        app.open_theme_studio(true);
    }
    if want_repair {
        app.settings_open = false;
        app.open_repair_modal();
    }
    if want_reset {
        app.confirm_reset_settings();
    }
    if want_export {
        app.export_profile();
    }
    if want_import {
        app.import_profile();
    }
    if want_pick_wall {
        app.pick_wallpaper();
    }
    if want_clear_wall {
        app.settings.wallpaper.clear();
        app.save_settings();
    }
    if let Some(k) = want_pick_ww {
        app.pick_ww_icon(&k);
    }
    if let Some(e) = want_pick_ext {
        app.pick_ext_icon(&e);
    }
    if want_close {
        app.settings_open = false;
    }
}

pub fn draw_theme_studio(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    if !app.studio_open {
        return;
    }

    let mut save = false;
    let mut cancel = false;
    let mut delete_name: Option<String> = None;

    egui::Window::new("Theme Studio - make your own theme")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 440.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(10.0)),
        )
        .show(ctx, |ui| {
            let d = &mut app.studio_draft;
            egui::Grid::new("studio_grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Name").size(11.5).color(theme.text_muted));
                        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(240.0).char_limit(24));
                    });
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Start from preset").size(11.5).color(theme.text_muted));
                        egui::ComboBox::from_id_salt("st_base_preset")
                            .selected_text(find_builtin(&app.studio_base).label)
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for bt in BUILTIN_THEMES {
                                    if ui.selectable_value(&mut app.studio_base, bt.id.to_string(), bt.label).clicked() {
                                        d.accent = bt.accent.into();
                                        d.bg = bt.bg.into();
                                        d.side = bt.side.into();
                                        d.text = bt.text.into();
                                        d.g1 = bt.g1.into();
                                        d.g2 = bt.g2.into();
                                    }
                                }
                            });
                    });
                    ui.end_row();

                    color_row(ui, "Accent colour", &mut d.accent, theme);
                    color_row(ui, "Text colour", &mut d.text, theme);
                    ui.end_row();

                    color_row(ui, "Window colour", &mut d.bg, theme);
                    color_row(ui, "Sidebar & top bar", &mut d.side, theme);
                    ui.end_row();

                    color_row(ui, "Background colour 1", &mut d.g1, theme);
                    color_row(ui, "Background colour 2", &mut d.g2, theme);
                    ui.end_row();

                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(format!("Background angle: {:.0} deg", d.ang)).size(11.5).color(theme.text_muted));
                        ui.add(egui::Slider::new(&mut d.ang, 0.0..=360.0).step_by(5.0));
                    });
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(format!("Window transparency: {:.0}%", d.pa * 100.0)).size(11.5).color(theme.text_muted));
                        ui.add(egui::Slider::new(&mut d.pa, 0.30..=1.0).step_by(0.02));
                    });
                    ui.end_row();

                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(format!("Corner roundness: {:.0} px", d.radius)).size(11.5).color(theme.text_muted));
                        ui.add(egui::Slider::new(&mut d.radius, 0.0..=28.0).step_by(1.0));
                    });
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(format!("Text size: {:.0} px", d.size)).size(11.5).color(theme.text_muted));
                        ui.add(egui::Slider::new(&mut d.size, 11.0..=16.0).step_by(1.0));
                    });
                    ui.end_row();

                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Font").size(11.5).color(theme.text_muted));
                        egui::ComboBox::from_id_salt("st_font_sel")
                            .selected_text(FONT_NAMES.get(d.font).copied().unwrap_or("Segoe UI"))
                            .show_ui(ui, |ui| {
                                for (idx, name) in FONT_NAMES.iter().enumerate() {
                                    ui.selectable_value(&mut d.font, idx, *name);
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Row spacing").size(11.5).color(theme.text_muted));
                        egui::ComboBox::from_id_salt("st_dens_sel")
                            .selected_text(&d.dens)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.dens, "compact".into(), "compact");
                                ui.selectable_value(&mut d.dens, "normal".into(), "normal");
                                ui.selectable_value(&mut d.dens, "roomy".into(), "roomy");
                            });
                    });
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Changes preview live behind this window. Export/Load profile carries custom themes.")
                    .size(11.0)
                    .color(theme.text_muted),
            );
            ui.separator();

            ui.horizontal(|ui| {
                if let Some(editing) = &app.studio_editing {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Delete theme").color(Color32::WHITE))
                                .fill(Color32::from_rgb(196, 43, 28)),
                        )
                        .clicked()
                    {
                        delete_name = Some(editing.clone());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Save theme").color(theme.on_accent))
                                .fill(theme.accent),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if save {
        app.save_theme_studio();
    } else if cancel {
        app.studio_open = false;
        app.studio_editing = None;
    } else if let Some(name) = delete_name {
        app.open_confirm(
            format!("Delete the theme \"{}\"?", name),
            true,
            "Delete",
            PendingAction::DeleteCustomTheme { name },
        );
    }
}

fn sub_label(ui: &mut Ui, text: &str, theme: &ResolvedTheme) {
    ui.label(
        egui::RichText::new(text)
            .size(10.5)
            .strong()
            .color(theme.text_muted),
    );
}

fn color_row(ui: &mut Ui, label: &str, hex: &mut String, theme: &ResolvedTheme) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(11.5)
                .color(theme.text_muted),
        );
        let mut col = parse_hex(hex).unwrap_or(Color32::GRAY);
        if ui.color_edit_button_srgba(&mut col).changed() {
            *hex = to_hex(col);
            changed = true;
        }
    });
    changed
}
