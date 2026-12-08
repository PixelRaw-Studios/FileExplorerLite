use crate::app::FileExplorerApp;
use crate::icons::paint_toolbar_icon;
use crate::themes::{mix, with_alpha, ResolvedTheme};
use crate::ui::background::{
    concentric_radii, paint_floating_panel, paint_liquid_capsule, paint_neon_glow_rect,
    paint_rounded_backdrop_blur,
};
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Layout, Pos2, Rect, Rounding, Sense, Shape, Stroke,
    TextEdit, TextureId, Ui, UiBuilder, Vec2, ViewportCommand,
};

/// Smooth hover animation helper (automatically disabled in Reduce Effects mode for 2GB RAM PCs).
fn anim_hover(_ctx: &egui::Context, _id: egui::Id, hovered: bool, _perf: bool) -> f32 {
    if hovered {
        1.0
    } else {
        0.0
    }
}

/// Draw crisp vector X glyph centered at `c` with half-size `r`.
fn paint_vector_x(painter: &egui::Painter, c: Pos2, r: f32, width: f32, color: Color32) {
    let st = Stroke::new(width, color);
    painter.line_segment(
        [Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)],
        st,
    );
    painter.line_segment(
        [Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)],
        st,
    );
}

/// Draw authentic macOS Finder traffic lights with crisp vector Close / Minimize / Maximize symbols.
/// Hovering any dot reveals all 3 symbols simultaneously, just like real macOS!
pub fn draw_macos_traffic_lights(ui: &mut Ui, is_maximized: bool) {
    let dots = [
        (
            Color32::from_rgb(255, 95, 86),
            Color32::from_rgb(122, 16, 12),
            "Close",
            0,
        ),
        (
            Color32::from_rgb(255, 189, 46),
            Color32::from_rgb(138, 86, 0),
            "Minimize",
            1,
        ),
        (
            Color32::from_rgb(40, 200, 64),
            Color32::from_rgb(10, 96, 24),
            "Maximize",
            2,
        ),
    ];

    let cluster_w = 13.0 * 3.0 + 7.5 * 2.0;
    let (cluster_rect, _) = ui.allocate_exact_size(Vec2::new(cluster_w, 16.0), Sense::hover());
    let cluster_hovered = ui
        .ctx()
        .pointer_hover_pos()
        .map(|p| cluster_rect.expand(2.0).contains(p))
        .unwrap_or(false);

    for (idx, (col, glyph_col, tip, kind)) in dots.iter().enumerate() {
        let cx = cluster_rect.left() + 6.5 + idx as f32 * (13.0 + 7.5);
        let cy = cluster_rect.center().y;
        let dot_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(13.0));
        let resp = ui.interact(dot_rect, ui.id().with(("mac_tl", kind)), Sense::click());
        let c = dot_rect.center();

        // Circle fill + crisp rim
        ui.painter().circle_filled(c, 6.0, *col);
        ui.painter().circle_stroke(
            c,
            6.0,
            Stroke::new(0.75_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 65)),
        );

        if cluster_hovered {
            match kind {
                0 => {
                    // Close: crisp vector X
                    paint_vector_x(ui.painter(), c, 2.7, 1.45, *glyph_col);
                }
                1 => {
                    // Minimize: crisp horizontal minus bar
                    ui.painter().line_segment(
                        [Pos2::new(c.x - 3.2, c.y), Pos2::new(c.x + 3.2, c.y)],
                        Stroke::new(1.5_f32, *glyph_col),
                    );
                }
                _ => {
                    // Maximize: authentic macOS diagonal corner triangles
                    let tri1 = vec![
                        Pos2::new(c.x - 2.9, c.y - 2.9),
                        Pos2::new(c.x + 1.0, c.y - 2.9),
                        Pos2::new(c.x - 2.9, c.y + 1.0),
                    ];
                    let tri2 = vec![
                        Pos2::new(c.x + 2.9, c.y + 2.9),
                        Pos2::new(c.x - 1.0, c.y + 2.9),
                        Pos2::new(c.x + 2.9, c.y - 1.0),
                    ];
                    ui.painter()
                        .add(Shape::convex_polygon(tri1, *glyph_col, Stroke::NONE));
                    ui.painter()
                        .add(Shape::convex_polygon(tri2, *glyph_col, Stroke::NONE));
                }
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.on_hover_text(*tip).clicked() {
            match kind {
                0 => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                1 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                _ => ui
                    .ctx()
                    .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized)),
            }
        }
    }
}

/// Windows 11 Explorer Style: Frameless Tab Titlebar with Win11 caption controls on the right.
pub fn draw_win11_tabs_row(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    row_rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
) {
    ui.painter()
        .rect_filled(row_rect, Rounding::ZERO, theme.bg_tabs);
    ui.painter().line_segment(
        [
            Pos2::new(row_rect.left(), row_rect.bottom()),
            Pos2::new(row_rect.right(), row_rect.bottom()),
        ],
        Stroke::new(1.0_f32, with_alpha(theme.border, 0.7)),
    );

    let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let drag_resp = ui.interact(
        row_rect,
        ui.id().with("win11_title_drag"),
        Sense::click_and_drag(),
    );
    if drag_resp.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag_resp.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    }

    let inner = Rect::from_min_max(
        Pos2::new(row_rect.left() + 10.0, row_rect.top() + 5.0),
        Pos2::new(row_rect.right() - 6.0, row_rect.bottom() - 4.0),
    );
    draw_tab_pills_bar(
        app,
        ui,
        inner,
        theme,
        screen_rect,
        blurred_tex,
        true,
        is_maximized,
    );
}

/// macOS Finder Style: Clean integrated tab strip (sits inside the right Finder pane, below toolbar).
pub fn draw_macos_tabs_strip(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    strip_rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
) {
    ui.painter()
        .rect_filled(strip_rect, Rounding::ZERO, with_alpha(theme.bg_tabs, 0.55));
    ui.painter().line_segment(
        [
            Pos2::new(strip_rect.left(), strip_rect.bottom()),
            Pos2::new(strip_rect.right(), strip_rect.bottom()),
        ],
        Stroke::new(1.0_f32, with_alpha(theme.border, 0.65)),
    );
    let inner = strip_rect.shrink2(Vec2::new(10.0, 3.0));
    draw_tab_pills_bar(
        app,
        ui,
        inner,
        theme,
        screen_rect,
        blurred_tex,
        false,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_pills_bar(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    inner: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
    show_win11_captions: bool,
    is_maximized: bool,
) {
    let mut switch_to: Option<u64> = None;
    let mut close_id: Option<u64> = None;
    let mut want_new_tab = false;
    let (_, _, _, item_r) = concentric_radii(theme);
    let tab_r = Rounding::same(item_r);

    ui.allocate_new_ui(UiBuilder::new().max_rect(inner), |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let tab_count = app.tabs.len();

            for tab in &app.tabs {
                let is_active = tab.id == app.active_tab_id;
                let tab_w = 160.0f32;
                let (trect, resp) = ui.allocate_exact_size(
                    Vec2::new(tab_w, inner.height().min(28.0)),
                    Sense::click(),
                );
                let h_t = anim_hover(
                    ui.ctx(),
                    ui.id().with(("tab_anim", tab.id)),
                    resp.hovered(),
                    theme.perf_mode,
                );

                let base_fill = if is_active {
                    theme.bg_tab_active
                } else {
                    mix(with_alpha(theme.bg_tab, 0.6), theme.bg_hover, h_t)
                };

                if is_active
                    && (theme.is_glass || theme.is_liquid || theme.is_macos)
                    && !theme.perf_mode
                    && theme.blur_opacity > 0.01
                {
                    if let Some(tex) = blurred_tex {
                        paint_rounded_backdrop_blur(
                            ui.painter(),
                            trect,
                            tab_r,
                            screen_rect,
                            tex,
                            with_alpha(Color32::WHITE, theme.blur_opacity),
                        );
                    }
                }
                ui.painter().rect_filled(trect, tab_r, base_fill);
                if is_active {
                    ui.painter().rect_stroke(
                        trect,
                        tab_r,
                        Stroke::new(1.0_f32, with_alpha(theme.text_main, 0.14)),
                    );
                    // Win11 subtle bottom accent pill (macOS keeps clean pill without underline)
                    if !(theme.is_macos || theme.is_liquid) {
                        let pill = Rect::from_center_size(
                            Pos2::new(trect.center().x, trect.bottom() - 2.0),
                            Vec2::new(26.0, 2.2),
                        );
                        ui.painter()
                            .rect_filled(pill, Rounding::same(1.1), theme.accent);
                    }
                    if theme.is_neon && !theme.perf_mode {
                        paint_neon_glow_rect(
                            ui.painter(),
                            trect,
                            tab_r,
                            theme.accent,
                            theme.neon_glow * 0.85,
                            false,
                        );
                    }
                }

                let title = tab.title();
                let short_title = if title.chars().count() > 16 {
                    format!("{}...", title.chars().take(14).collect::<String>())
                } else {
                    title
                };
                ui.painter().text(
                    Pos2::new(trect.left() + 11.0, trect.center().y),
                    Align2::LEFT_CENTER,
                    short_title,
                    FontId::proportional(12.0),
                    if is_active {
                        theme.text_main
                    } else {
                        theme.text_muted
                    },
                );

                // Crisp centered vector X close button
                let close_rect = Rect::from_center_size(
                    Pos2::new(trect.right() - 14.0, trect.center().y),
                    Vec2::splat(16.0),
                );
                let close_resp = ui.interact(
                    close_rect,
                    ui.id().with(("close_tab", tab.id)),
                    Sense::click(),
                );
                if tab_count > 1 {
                    if close_resp.hovered() {
                        ui.painter()
                            .rect_filled(close_rect, Rounding::same(4.5), theme.bg_hover);
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let x_col = if close_resp.hovered() {
                        theme.text_main
                    } else {
                        theme.text_muted
                    };
                    paint_vector_x(ui.painter(), close_rect.center(), 3.2, 1.35, x_col);
                    if close_resp.clicked() {
                        close_id = Some(tab.id);
                    }
                }

                if resp.clicked() && !close_resp.clicked() {
                    switch_to = Some(tab.id);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
            }

            // New tab (+) button
            let (plus_rect, plus_resp) =
                ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
            let pt = anim_hover(
                ui.ctx(),
                ui.id().with("newtab_anim"),
                plus_resp.hovered(),
                theme.perf_mode,
            );
            if pt > 0.01 {
                ui.painter().rect_filled(
                    plus_rect,
                    Rounding::same(item_r),
                    with_alpha(theme.bg_hover, pt),
                );
            }
            if plus_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            paint_toolbar_icon(
                ui.painter(),
                plus_rect.shrink(4.5),
                "plus",
                theme.text_muted,
            );
            if plus_resp.on_hover_text("New tab (Ctrl+T)").clicked() {
                want_new_tab = true;
            }

            if show_win11_captions {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    draw_win11_caption_buttons(ui, is_maximized, theme);
                });
            }
        });
    });

    if let Some(id) = switch_to {
        app.switch_tab(id);
    }
    if let Some(id) = close_id {
        app.close_tab(id);
    }
    if want_new_tab {
        app.new_tab("Home");
    }
}

fn draw_win11_caption_buttons(ui: &mut Ui, is_maximized: bool, theme: &ResolvedTheme) {
    // Close
    let (r_close, resp_close) = ui.allocate_exact_size(Vec2::new(36.0, 28.0), Sense::click());
    let ct = anim_hover(
        ui.ctx(),
        ui.id().with("cap_close"),
        resp_close.hovered(),
        theme.perf_mode,
    );
    if ct > 0.01 {
        ui.painter().rect_filled(
            r_close,
            Rounding::same(6.0),
            with_alpha(Color32::from_rgb(232, 17, 35), ct),
        );
    }
    if resp_close.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let cc = if ct > 0.4 {
        Color32::WHITE
    } else {
        theme.text_main
    };
    paint_vector_x(ui.painter(), r_close.center(), 4.5, 1.35, cc);
    if resp_close.on_hover_text("Close").clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }

    // Maximize / Restore
    let (r_max, resp_max) = ui.allocate_exact_size(Vec2::new(34.0, 28.0), Sense::click());
    let mt = anim_hover(
        ui.ctx(),
        ui.id().with("cap_max"),
        resp_max.hovered(),
        theme.perf_mode,
    );
    if mt > 0.01 {
        ui.painter()
            .rect_filled(r_max, Rounding::same(6.0), with_alpha(theme.bg_hover, mt));
    }
    if resp_max.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_stroke(
        Rect::from_center_size(r_max.center(), Vec2::splat(9.0)),
        Rounding::same(1.5),
        Stroke::new(1.2_f32, theme.text_main),
    );
    if resp_max
        .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
        .clicked()
    {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    }

    // Minimize
    let (r_min, resp_min) = ui.allocate_exact_size(Vec2::new(34.0, 28.0), Sense::click());
    let nt = anim_hover(
        ui.ctx(),
        ui.id().with("cap_min"),
        resp_min.hovered(),
        theme.perf_mode,
    );
    if nt > 0.01 {
        ui.painter()
            .rect_filled(r_min, Rounding::same(6.0), with_alpha(theme.bg_hover, nt));
    }
    if resp_min.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mc = r_min.center();
    ui.painter().line_segment(
        [
            Pos2::new(mc.x - 5.0, mc.y + 1.0),
            Pos2::new(mc.x + 5.0, mc.y + 1.0),
        ],
        Stroke::new(1.3_f32, theme.text_main),
    );
    if resp_min.on_hover_text("Minimize").clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

/// Authentic macOS Liquid Glass Finder Toolbar:
/// Floating glass capsule pills (`< | >`, `[ List | Icons ]`, Search pill, and Actions capsule)
/// with frosted backdrop blur, dynamic specular rim, and smooth liquid hover/press breathing.
#[allow(clippy::too_many_arguments)]
pub fn draw_macos_finder_toolbar(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    bar_rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
) {
    let is_max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let dr = ui.interact(
        bar_rect,
        ui.id().with("macos_finder_drag"),
        Sense::click_and_drag(),
    );
    if dr.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if dr.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
    }

    let (can_back, can_fwd, is_loading, title_text) = app
        .active_tab()
        .map(|t| (!t.hist.is_empty(), !t.fwd.is_empty(), t.loading, t.title()))
        .unwrap_or((false, false, false, "Home".to_string()));

    let mut action: Option<&'static str> = None;
    let mut submit_address = false;
    let mut submit_search = false;
    let mut clear_search = false;

    let pill_active_bg = if theme.is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 235)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    };
    let div_col = with_alpha(theme.text_main, if theme.is_light { 0.12 } else { 0.16 });

    ui.painter().line_segment(
        [
            Pos2::new(bar_rect.left(), bar_rect.bottom()),
            Pos2::new(bar_rect.right(), bar_rect.bottom()),
        ],
        Stroke::new(1.0_f32, with_alpha(theme.border, 0.55)),
    );
    ui.allocate_new_ui(
        UiBuilder::new().max_rect(bar_rect.shrink2(Vec2::new(14.0, 8.0))),
        |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;

                // 1. Floating Liquid Glass Capsule: < | > Back/Forward
                let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 30.0), Sense::hover());
                let left_r = Rect::from_min_max(
                    seg_rect.min,
                    Pos2::new(seg_rect.center().x, seg_rect.bottom()),
                );
                let right_r = Rect::from_min_max(
                    Pos2::new(seg_rect.center().x, seg_rect.top()),
                    seg_rect.max,
                );
                let b_resp = ui.interact(
                    left_r,
                    ui.id().with("mac_back"),
                    if can_back {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let f_resp = ui.interact(
                    right_r,
                    ui.id().with("mac_fwd"),
                    if can_fwd {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );

                let nav_hov = anim_hover(
                    ui.ctx(),
                    ui.id().with("mac_nav_pill_h"),
                    b_resp.hovered() || f_resp.hovered(),
                    theme.perf_mode,
                );
                let nav_press = anim_hover(
                    ui.ctx(),
                    ui.id().with("mac_nav_pill_p"),
                    (can_back && b_resp.is_pointer_button_down_on())
                        || (can_fwd && f_resp.is_pointer_button_down_on()),
                    theme.perf_mode,
                );
                paint_liquid_capsule(
                    ui.painter(),
                    seg_rect,
                    theme,
                    screen_rect,
                    blurred_tex,
                    nav_hov,
                    nav_press,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(seg_rect.center().x, seg_rect.top() + 6.0),
                        Pos2::new(seg_rect.center().x, seg_rect.bottom() - 6.0),
                    ],
                    Stroke::new(1.0_f32, div_col),
                );

                if can_back && b_resp.hovered() {
                    ui.painter().rect_filled(
                        left_r.shrink(2.0),
                        Rounding::same(13.0),
                        theme.bg_hover,
                    );
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_chevron(
                    ui.painter(),
                    left_r.center(),
                    true,
                    if can_back {
                        theme.text_main
                    } else {
                        with_alpha(theme.text_muted, 0.35)
                    },
                );
                if can_back && b_resp.on_hover_text("Back (Alt+Left)").clicked() {
                    action = Some("back");
                }

                if can_fwd && f_resp.hovered() {
                    ui.painter().rect_filled(
                        right_r.shrink(2.0),
                        Rounding::same(13.0),
                        theme.bg_hover,
                    );
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_chevron(
                    ui.painter(),
                    right_r.center(),
                    false,
                    if can_fwd {
                        theme.text_main
                    } else {
                        with_alpha(theme.text_muted, 0.35)
                    },
                );
                if can_fwd && f_resp.on_hover_text("Forward (Alt+Right)").clicked() {
                    action = Some("fwd");
                }

                // 2. Bold Finder Folder Title (click or Ctrl+L to edit full path inline)
                if app.editing_address || app.focus_address {
                    let edit_w = (ui.available_width() - 420.0).clamp(140.0, 320.0);
                    let (erect, _) =
                        ui.allocate_exact_size(Vec2::new(edit_w, 30.0), Sense::hover());
                    paint_liquid_capsule(
                        ui.painter(),
                        erect,
                        theme,
                        screen_rect,
                        blurred_tex,
                        0.6,
                        0.0,
                    );
                    ui.painter().rect_stroke(
                        erect,
                        Rounding::same(15.0),
                        Stroke::new(1.3_f32, theme.accent),
                    );
                    ui.allocate_new_ui(
                        UiBuilder::new().max_rect(erect.shrink2(Vec2::new(12.0, 3.0))),
                        |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                let te = TextEdit::singleline(&mut app.address_text)
                                    .desired_width(edit_w - 24.0)
                                    .frame(false)
                                    .text_color(theme.text_main)
                                    .hint_text("Type a path or Home...");
                                let resp = ui.add(te);
                                if app.focus_address {
                                    resp.request_focus();
                                    app.focus_address = false;
                                    app.editing_address = true;
                                }
                                if resp.has_focus() {
                                    app.text_input_focused = true;
                                }
                                if resp.lost_focus() {
                                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        submit_address = true;
                                    }
                                    app.editing_address = false;
                                }
                            });
                        },
                    );
                } else {
                    let (fic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    crate::icons::paint_glyph(
                        ui.painter(),
                        fic_r,
                        if title_text == "Home" {
                            "home"
                        } else {
                            "folder"
                        },
                        theme.folder_color,
                        1.5,
                    );
                    let short_t = if title_text.chars().count() > 24 {
                        format!("{}...", title_text.chars().take(22).collect::<String>())
                    } else {
                        title_text
                    };
                    let t_btn = ui.add(
                        egui::Button::new(
                            egui::RichText::new(short_t)
                                .size(14.5)
                                .strong()
                                .color(theme.text_main),
                        )
                        .frame(false),
                    );
                    if t_btn.hovered() {
                        ui.painter().rect_filled(
                            t_btn.rect.expand2(Vec2::new(7.0, 3.0)),
                            Rounding::same(10.0),
                            with_alpha(theme.bg_hover, 0.75),
                        );
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if t_btn.on_hover_text("Click to edit path (Ctrl+L)").clicked() {
                        app.editing_address = true;
                        app.focus_address = true;
                    }
                }

                // Right-aligned macOS Finder Controls (Clean Search pill + 4-mode View Switcher pill — zero clutter!)
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    // 1. Clean Spotlight Search Pill (far right)
                    let (srect, _) = ui.allocate_exact_size(Vec2::new(194.0, 28.0), Sense::hover());
                    let s_hov = anim_hover(
                        ui.ctx(),
                        ui.id().with("mac_search_pill_h"),
                        ui.ctx()
                            .pointer_hover_pos()
                            .map(|p| srect.contains(p))
                            .unwrap_or(false),
                        theme.perf_mode,
                    );
                    paint_liquid_capsule(
                        ui.painter(),
                        srect,
                        theme,
                        screen_rect,
                        blurred_tex,
                        s_hov,
                        0.0,
                    );
                    let sr = Rounding::same(14.0);
                    if is_loading {
                        ui.painter()
                            .rect_stroke(srect, sr, Stroke::new(1.3_f32, theme.accent));
                    }

                    let mut search_focused = false;
                    let has_query = !app.search_text.is_empty();
                    let s_inner = srect.shrink2(Vec2::new(11.0, 2.0));
                    ui.allocate_new_ui(UiBuilder::new().max_rect(s_inner), |ui| {
                        ui.set_clip_rect(s_inner);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (s_ic, s_ic_resp) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                            paint_toolbar_icon(ui.painter(), s_ic, "search", theme.text_muted);
                            if s_ic_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if s_ic_resp.clicked() {
                                submit_search = true;
                            }
                            let te_w = if has_query { 130.0 } else { 148.0 };
                            let te = TextEdit::singleline(&mut app.search_text)
                                .desired_width(te_w)
                                .frame(false)
                                .text_color(theme.text_main)
                                .hint_text("Search");
                            let resp = ui.add(te);
                            if app.focus_search {
                                resp.request_focus();
                                app.focus_search = false;
                            }
                            if (resp.lost_focus() || resp.has_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                submit_search = true;
                            }
                            if (resp.lost_focus() || resp.has_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                clear_search = true;
                            }
                            search_focused = resp.has_focus();
                            if search_focused {
                                app.text_input_focused = true;
                            }
                            if search_focused {
                                app.text_input_focused = true;
                            }
                            if has_query {
                                let (cr, cresp) =
                                    ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                                if cresp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                paint_vector_x(
                                    ui.painter(),
                                    cr.center(),
                                    3.0,
                                    1.3,
                                    theme.text_muted,
                                );
                                if cresp.clicked() {
                                    clear_search = true;
                                }
                            }
                        });
                    });
                    if search_focused {
                        ui.painter()
                            .rect_stroke(srect, sr, Stroke::new(1.5_f32, theme.accent));
                    }

                    // 2. 4-Segment View Switcher Pill: [ Icons | Details | List | Tiles ]
                    let (vrect, _) = ui.allocate_exact_size(Vec2::new(124.0, 28.0), Sense::hover());
                    let seg_w = (vrect.width() - 4.0) / 4.0;
                    let view_specs: [(&str, &str, &str, &str); 4] = [
                        ("grid", "Icons view", "grid", "view_grid"),
                        ("list", "Details view", "details", "view_details"),
                        ("columns", "List view (compact)", "list", "view_list"),
                        ("tiles", "Tiles view", "tiles", "view_tiles"),
                    ];
                    let any_hov = ui
                        .ctx()
                        .pointer_hover_pos()
                        .map(|p| vrect.contains(p))
                        .unwrap_or(false);
                    let v_hov = anim_hover(
                        ui.ctx(),
                        ui.id().with("mac_view_pill_h"),
                        any_hov,
                        theme.perf_mode,
                    );
                    paint_liquid_capsule(
                        ui.painter(),
                        vrect,
                        theme,
                        screen_rect,
                        blurred_tex,
                        v_hov,
                        0.0,
                    );

                    for (idx, (ic, tip, mode, act_key)) in view_specs.iter().enumerate() {
                        let sr_seg = Rect::from_min_size(
                            Pos2::new(vrect.left() + 2.0 + idx as f32 * seg_w, vrect.top() + 2.0),
                            Vec2::new(seg_w, vrect.height() - 4.0),
                        );
                        let resp =
                            ui.interact(sr_seg, ui.id().with(("mac_vseg", *mode)), Sense::click());
                        let is_act = app.settings.view == *mode;
                        if is_act {
                            ui.painter()
                                .rect_filled(sr_seg, Rounding::same(11.0), pill_active_bg);
                            let rim = if theme.is_light {
                                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 45)
                            };
                            ui.painter().rect_stroke(
                                sr_seg,
                                Rounding::same(11.0),
                                Stroke::new(0.8_f32, rim),
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                sr_seg,
                                Rounding::same(11.0),
                                with_alpha(theme.bg_hover, 0.7),
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        paint_toolbar_icon(
                            ui.painter(),
                            Rect::from_center_size(sr_seg.center(), Vec2::splat(15.0)),
                            ic,
                            if is_act {
                                theme.text_main
                            } else {
                                theme.text_muted
                            },
                        );
                        if resp.on_hover_text(*tip).clicked() && !is_act {
                            action = Some(*act_key);
                        }
                    }
                });
            });
        },
    );

    if submit_address {
        let v = app.address_text.trim().to_string();
        if v.is_empty() || v.eq_ignore_ascii_case("home") {
            app.go("Home", false);
        } else {
            app.go(&v, false);
        }
    }
    if submit_search {
        let q = app.search_text.trim().to_string();
        app.do_search(&q);
    }
    if clear_search {
        app.search_text.clear();
        if let Some(p) = app
            .active_tab()
            .filter(|t| t.search.is_some())
            .map(|t| t.path.clone())
        {
            app.load_dir(&p);
        }
    }
    if let Some(act) = action {
        match act {
            "back" => app.go_back(),
            "fwd" => app.go_fwd(),
            "reload" => app.reload(),
            "view_details" => {
                app.settings.view = "details".to_string();
                app.save_settings();
            }
            "view_grid" => {
                app.settings.view = "grid".to_string();
                app.save_settings();
            }
            "view_list" => {
                app.settings.view = "list".to_string();
                app.save_settings();
            }
            "view_tiles" => {
                app.settings.view = "tiles".to_string();
                app.save_settings();
            }
            "repair" => app.open_repair_modal(),
            "settings" => app.settings_open = !app.settings_open,
            _ => {}
        }
    }
}

/// Authentic macOS Finder Bottom Path Bar (`Home › C: › Users › ...`).
pub fn draw_macos_path_bar(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    path_rect: Rect,
    theme: &ResolvedTheme,
    status_text: &str,
) {
    ui.painter().line_segment(
        [
            Pos2::new(path_rect.left() + 1.0, path_rect.top()),
            Pos2::new(path_rect.right() - 1.0, path_rect.top()),
        ],
        Stroke::new(1.0_f32, with_alpha(theme.border, 0.7)),
    );

    let cur_path = app
        .active_tab()
        .map(|t| t.path.clone())
        .unwrap_or_else(|| "Home".to_string());
    let crumbs = build_breadcrumbs(&cur_path);
    let mut nav_crumb: Option<String> = None;

    ui.allocate_new_ui(
        UiBuilder::new().max_rect(path_rect.shrink2(Vec2::new(12.0, 2.0))),
        |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (idx, (label, target)) in crumbs.iter().enumerate() {
                    if idx > 0 {
                        ui.label(
                            egui::RichText::new("›")
                                .size(12.5)
                                .color(with_alpha(theme.text_muted, 0.65)),
                        );
                    }
                    let is_last = idx + 1 == crumbs.len();
                    let btn = ui.add(
                        egui::Button::new(egui::RichText::new(label).size(11.5).color(
                            if is_last {
                                theme.text_main
                            } else {
                                theme.text_muted
                            },
                        ))
                        .frame(false),
                    );
                    if btn.hovered() {
                        ui.painter().rect_filled(
                            btn.rect.expand2(Vec2::new(4.0, 1.0)),
                            Rounding::same(5.0),
                            theme.bg_hover,
                        );
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if btn.clicked() {
                        nav_crumb = Some(target.clone());
                    }
                }
                let rem = ui.available_rect_before_wrap();
                if rem.width() > 20.0 {
                    let sp = ui.allocate_rect(rem, Sense::click());
                    if sp.clicked() {
                        app.editing_address = true;
                        app.focus_address = true;
                    }
                }
            });
        },
    );

    if !status_text.is_empty() {
        ui.painter().text(
            Pos2::new(path_rect.right() - 12.0, path_rect.center().y),
            Align2::RIGHT_CENTER,
            status_text,
            FontId::proportional(11.0),
            with_alpha(theme.text_muted, 0.85),
        );
    }

    if let Some(p) = nav_crumb {
        app.go(&p, false);
    }
}

fn paint_chevron(painter: &egui::Painter, center: Pos2, left: bool, color: Color32) {
    let dx = if left { 2.5 } else { -2.5 };
    let tip = Pos2::new(center.x - dx, center.y);
    let top = Pos2::new(center.x + dx, center.y - 4.5);
    let bot = Pos2::new(center.x + dx, center.y + 4.5);
    let st = Stroke::new(1.7_f32, color);
    painter.line_segment([top, tip], st);
    painter.line_segment([tip, bot], st);
}

/// Windows 11 Explorer Navigation & Search Toolbar:
/// Exact geometric layout — zero collision between Address Bar, Search Bar, and right icons!
#[allow(clippy::too_many_arguments)]
pub fn draw_nav_toolbar(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    bar_rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
    paint_panel: bool,
    allow_window_drag: bool,
) {
    let (panel_r, _, input_r, item_r) = concentric_radii(theme);

    if paint_panel {
        paint_floating_panel(
            ui.painter(),
            bar_rect,
            theme.bg_topbar,
            Rounding::same(panel_r),
            theme,
            screen_rect,
            blurred_tex,
        );
    }

    if allow_window_drag {
        let is_max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let dr = ui.interact(
            bar_rect,
            ui.id().with("nav_toolbar_drag"),
            Sense::click_and_drag(),
        );
        if dr.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if dr.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
        }
    }

    let (can_back, can_fwd, can_up, is_loading, cur_path) = app
        .active_tab()
        .map(|t| {
            (
                !t.hist.is_empty(),
                !t.fwd.is_empty(),
                t.path != "Home",
                t.loading,
                t.path.clone(),
            )
        })
        .unwrap_or((false, false, false, false, "Home".to_string()));

    let mut action: Option<&'static str> = None;
    let mut submit_address = false;
    let mut nav_crumb: Option<String> = None;
    let mut submit_search = false;
    let mut clear_search = false;

    // Exact symmetric geometry inside bar_rect
    const PAD_X: f32 = 10.0;
    const BTN_W: f32 = 30.0;
    const BTN_H: f32 = 28.0;
    const BTN_GAP: f32 = 4.0;
    const SECTION_GAP: f32 = 8.0;
    const BAR_H: f32 = 30.0;
    const SEARCH_W: f32 = 224.0;

    let cy = bar_rect.center().y;
    let left_x = bar_rect.left() + PAD_X;
    let right_x = bar_rect.right() - PAD_X;

    // 1. Left navigation buttons (4 buttons)
    let left_specs: [(&str, &str, bool, &str); 4] = [
        ("back", "Back (Alt+Left)", can_back, "back"),
        ("fwd", "Forward (Alt+Right)", can_fwd, "fwd"),
        ("up", "Up (Alt+Up)", can_up, "up"),
        ("refresh", "Refresh (F5)", true, "reload"),
    ];
    let mut cur_x = left_x;
    for (ic, tip, enabled, act) in left_specs {
        let r = Rect::from_center_size(Pos2::new(cur_x + BTN_W * 0.5, cy), Vec2::new(BTN_W, BTN_H));
        if icon_btn_at(ui, r, ic, tip, enabled, item_r, theme) {
            action = Some(act);
        }
        cur_x += BTN_W + BTN_GAP;
    }
    let addr_left = cur_x - BTN_GAP + SECTION_GAP;

    // 2. Right action buttons (3 buttons, symmetric 10px right padding + 5px gap)
    let view_icon = match app.settings.view.as_str() {
        "grid" => "grid",
        "list" => "columns",
        "tiles" => "tiles",
        _ => "list",
    };
    let right_specs: [(&str, &str, &str); 3] = [
        ("gear", "Settings", "settings"),
        ("shield", "Repair & Tools", "repair"),
        (
            view_icon,
            "Cycle view: Details / Icons / List / Tiles",
            "view",
        ),
    ];
    let mut rx = right_x;
    for (ic, tip, act) in right_specs {
        let r = Rect::from_center_size(Pos2::new(rx - BTN_W * 0.5, cy), Vec2::new(BTN_W, BTN_H));
        if icon_btn_at(ui, r, ic, tip, true, item_r, theme) {
            action = Some(act);
        }
        rx -= BTN_W + 5.0;
    }
    let search_right = rx + 5.0 - SECTION_GAP;
    let search_left = (search_right - SEARCH_W).max(addr_left + 140.0 + SECTION_GAP);
    let addr_right = (search_left - SECTION_GAP).max(addr_left + 120.0);

    // 3. Address Bar (exact 30px height, zero overlap)
    let addr_rect = Rect::from_min_max(
        Pos2::new(addr_left, cy - BAR_H * 0.5),
        Pos2::new(addr_right, cy + BAR_H * 0.5),
    );
    let addr_r = Rounding::same(input_r);
    ui.painter().rect_filled(addr_rect, addr_r, theme.bg_input);
    ui.painter().rect_stroke(
        addr_rect,
        addr_r,
        Stroke::new(1.0_f32, with_alpha(theme.text_main, 0.12)),
    );

    let mut addr_focused = false;
    let addr_inner = addr_rect.shrink2(Vec2::new(10.0, 2.0));
    ui.allocate_new_ui(UiBuilder::new().max_rect(addr_inner), |ui| {
        ui.set_clip_rect(addr_inner);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if app.editing_address || app.focus_address {
                let te = TextEdit::singleline(&mut app.address_text)
                    .desired_width(addr_inner.width().max(40.0))
                    .frame(false)
                    .text_color(theme.text_main)
                    .hint_text("Type a path or Home...");
                let resp = ui.add(te);
                if app.focus_address {
                    resp.request_focus();
                    app.focus_address = false;
                    app.editing_address = true;
                }
                if resp.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit_address = true;
                    }
                    app.editing_address = false;
                }
                addr_focused = resp.has_focus();
                if addr_focused {
                    app.text_input_focused = true;
                }
            } else {
                let crumbs = build_breadcrumbs(&cur_path);
                ui.spacing_mut().item_spacing.x = 2.0;
                for (idx, (label, target)) in crumbs.iter().enumerate() {
                    if idx > 0 {
                        ui.label(egui::RichText::new("›").size(12.0).color(theme.text_muted));
                    }
                    let is_last = idx + 1 == crumbs.len();
                    let btn = ui.add(
                        egui::Button::new(egui::RichText::new(label).size(12.5).color(
                            if is_last {
                                theme.text_main
                            } else {
                                theme.text_muted
                            },
                        ))
                        .frame(false),
                    );
                    if btn.hovered() {
                        ui.painter().rect_filled(
                            btn.rect.expand2(Vec2::new(4.0, 1.0)),
                            Rounding::same(5.0),
                            theme.bg_hover,
                        );
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if btn.clicked() {
                        nav_crumb = Some(target.clone());
                    }
                }
                let rem = ui.available_rect_before_wrap();
                if rem.width() > 8.0 {
                    let sp = ui.allocate_rect(rem, Sense::click());
                    if sp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Text);
                    }
                    if sp.clicked() {
                        app.editing_address = true;
                        app.focus_address = true;
                    }
                }
            }
        });
    });
    if addr_focused {
        ui.painter()
            .rect_stroke(addr_rect, addr_r, Stroke::new(1.3_f32, theme.accent));
        if theme.is_neon && !theme.perf_mode {
            paint_neon_glow_rect(
                ui.painter(),
                addr_rect,
                addr_r,
                theme.accent,
                theme.neon_glow * 0.9,
                false,
            );
        }
    }

    // 4. Search Bar (exact 30px height, 8px clear gap on left & right)
    let search_rect = Rect::from_min_max(
        Pos2::new(search_left, cy - BAR_H * 0.5),
        Pos2::new(search_right, cy + BAR_H * 0.5),
    );
    let search_r = Rounding::same(input_r);
    ui.painter()
        .rect_filled(search_rect, search_r, theme.bg_input);
    ui.painter().rect_stroke(
        search_rect,
        search_r,
        Stroke::new(
            1.0_f32,
            if is_loading {
                theme.accent
            } else {
                with_alpha(theme.text_main, 0.12)
            },
        ),
    );

    let mut search_focused = false;
    let has_query = !app.search_text.is_empty();
    let search_inner = search_rect.shrink2(Vec2::new(9.0, 2.0));
    ui.allocate_new_ui(UiBuilder::new().max_rect(search_inner), |ui| {
        ui.set_clip_rect(search_inner);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (s_ic, s_ic_resp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
            paint_toolbar_icon(ui.painter(), s_ic, "search", theme.text_muted);
            if s_ic_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if s_ic_resp.clicked() {
                submit_search = true;
            }
            let te_w = (search_inner.width() - if has_query { 42.0 } else { 24.0 }).max(40.0);
            let te = TextEdit::singleline(&mut app.search_text)
                .desired_width(te_w)
                .frame(false)
                .text_color(theme.text_main)
                .hint_text("Search...");
            let resp = ui.add(te);
            if app.focus_search {
                resp.request_focus();
                app.focus_search = false;
            }
            if (resp.lost_focus() || resp.has_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                submit_search = true;
            }
            if (resp.lost_focus() || resp.has_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                clear_search = true;
            }
            search_focused = resp.has_focus();
            if has_query {
                let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
                if cresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_vector_x(ui.painter(), cr.center(), 3.2, 1.3, theme.text_muted);
                if cresp.clicked() {
                    clear_search = true;
                }
            }
        });
    });
    if search_focused {
        ui.painter()
            .rect_stroke(search_rect, search_r, Stroke::new(1.3_f32, theme.accent));
        if theme.is_neon && !theme.perf_mode {
            paint_neon_glow_rect(
                ui.painter(),
                search_rect,
                search_r,
                theme.accent,
                theme.neon_glow * 0.9,
                false,
            );
        }
    }

    if let Some(p) = nav_crumb {
        app.go(&p, false);
    }
    if submit_address {
        let v = app.address_text.trim().to_string();
        if v.is_empty() || v.eq_ignore_ascii_case("home") {
            app.go("Home", false);
        } else {
            app.go(&v, false);
        }
    }
    if submit_search {
        let q = app.search_text.trim().to_string();
        app.do_search(&q);
    }
    if clear_search {
        app.search_text.clear();
        if let Some(p) = app
            .active_tab()
            .filter(|t| t.search.is_some())
            .map(|t| t.path.clone())
        {
            app.load_dir(&p);
        }
    }
    if let Some(act) = action {
        match act {
            "back" => app.go_back(),
            "fwd" => app.go_fwd(),
            "up" => app.go_up(),
            "reload" => app.reload(),
            "view" => app.toggle_view(),
            "repair" => app.open_repair_modal(),
            "settings" => app.settings_open = !app.settings_open,
            _ => {}
        }
    }
}

fn build_breadcrumbs(path: &str) -> Vec<(String, String)> {
    if path == "Home" || path.is_empty() {
        return vec![("Home".into(), "Home".into())];
    }
    let mut out = vec![("Home".into(), "Home".into())];
    if path == "/" {
        out.push(("/".into(), "/".into()));
        return out;
    }
    let sep = if path.contains('\\') { '\\' } else { '/' };
    let mut acc = String::new();
    for (idx, part) in path.split(sep).filter(|s| !s.is_empty()).enumerate() {
        if idx == 0 && sep == '/' {
            acc = format!("/{}", part);
        } else if idx == 0 && part.ends_with(':') {
            acc = format!("{}\\", part);
        } else {
            if !acc.ends_with(sep) {
                acc.push(sep);
            }
            acc.push_str(part);
        }
        out.push((part.to_string(), acc.clone()));
    }
    if out.len() > 5 {
        let mut trimmed = vec![out[0].clone(), ("...".into(), out[out.len() - 4].1.clone())];
        trimmed.extend_from_slice(&out[out.len() - 3..]);
        return trimmed;
    }
    out
}

#[allow(dead_code)]
fn icon_btn(
    ui: &mut Ui,
    icon: &str,
    tip: &str,
    enabled: bool,
    radius: f32,
    theme: &ResolvedTheme,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), sense);
    let ht = anim_hover(
        ui.ctx(),
        ui.id().with(("tb_btn", icon)),
        enabled && resp.hovered(),
        theme.perf_mode,
    );
    if ht > 0.01 {
        ui.painter()
            .rect_filled(rect, Rounding::same(radius), with_alpha(theme.bg_hover, ht));
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let col = if enabled {
        theme.text_main
    } else {
        with_alpha(theme.text_muted, 0.35)
    };
    paint_toolbar_icon(ui.painter(), rect.shrink(5.5), icon, col);
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}

fn icon_btn_at(
    ui: &mut Ui,
    rect: Rect,
    icon: &str,
    tip: &str,
    enabled: bool,
    radius: f32,
    theme: &ResolvedTheme,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.id().with(("tb_at", icon)), sense);
    let ht = anim_hover(
        ui.ctx(),
        ui.id().with(("tb_at_anim", icon)),
        enabled && resp.hovered(),
        theme.perf_mode,
    );
    if ht > 0.01 {
        ui.painter()
            .rect_filled(rect, Rounding::same(radius), with_alpha(theme.bg_hover, ht));
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let col = if enabled {
        theme.text_main
    } else {
        with_alpha(theme.text_muted, 0.35)
    };
    paint_toolbar_icon(ui.painter(), rect.shrink(5.5), icon, col);
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}
