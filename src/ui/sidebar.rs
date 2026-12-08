use crate::app::FileExplorerApp;
use crate::icons::{paint_glyph, paint_special_icon, paint_toolbar_icon};
use crate::themes::{with_alpha, ResolvedTheme};
use crate::ui::background::{concentric_radii, paint_rounded_backdrop_blur};
use crate::ui::topbar::draw_macos_traffic_lights;
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke,
    TextureId, Ui, Vec2, ViewportCommand,
};

pub fn draw_sidebar(
    app: &mut FileExplorerApp,
    ui: &mut Ui,
    rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
    macos_mode: bool,
) {
    let (_, _, _, item_r) = concentric_radii(theme);
    if macos_mode {
        // Authentic macOS Finder flush full-height frosted sidebar (touching top/left/bottom, crisp 1px right divider)
        if theme.is_glass && !theme.perf_mode && theme.blur_opacity > 0.01 {
            if let Some(tex) = blurred_tex {
                paint_rounded_backdrop_blur(
                    ui.painter(),
                    rect,
                    Rounding::ZERO,
                    screen_rect,
                    tex,
                    with_alpha(Color32::WHITE, theme.blur_opacity),
                );
            }
        }
        ui.painter()
            .rect_filled(rect, Rounding::ZERO, theme.bg_sidebar);
        let div_col = if theme.is_light {
            Color32::from_rgba_unmultiplied(0, 0, 0, 24)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        };
        ui.painter().line_segment(
            [
                Pos2::new(rect.right(), rect.top()),
                Pos2::new(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0_f32, div_col),
        );
    } else {
        // Seamless edge-to-edge Windows 11 Explorer sidebar with crisp right hairline (zero seam!)
        ui.painter()
            .rect_filled(rect, Rounding::ZERO, theme.bg_sidebar);
        ui.painter().line_segment(
            [
                Pos2::new(rect.right(), rect.top()),
                Pos2::new(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0_f32, theme.border),
        );
    }

    let active_path = app
        .active_tab()
        .map(|t| t.path.clone())
        .unwrap_or_else(|| "Home".to_string());

    let mut navigate_to: Option<String> = None;
    let mut unpin_path: Option<String> = None;
    let ctx = ui.ctx().clone();

    let mut list_rect = rect.shrink2(Vec2::new(8.0, 10.0));

    let mut side_footer_act: Option<&'static str> = None;
    // In macOS Finder mode, traffic lights sit in a 46px header aligned horizontally with the topbar!
    if macos_mode {
        let header_h = 46.0;
        let footer_h = 34.0;
        let hdr_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), header_h));
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let dr = ui.interact(
            hdr_rect,
            ui.id().with("macos_side_drag"),
            Sense::click_and_drag(),
        );
        if dr.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if dr.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
        }
        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(
                Pos2::new(hdr_rect.left() + 16.0, hdr_rect.top() + 17.0),
                Pos2::new(hdr_rect.right() - 10.0, hdr_rect.bottom()),
            )),
            |ui| {
                draw_macos_traffic_lights(ui, is_max);
            },
        );
        list_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 8.0, rect.top() + header_h + 2.0),
            Pos2::new(
                rect.right() - 8.0,
                (rect.bottom() - footer_h - 4.0).max(rect.top() + header_h + 40.0),
            ),
        );

        // Clean bottom utility bar in macOS sidebar (New Tab, Refresh, Repair, Settings) — keeps topbar 100% uncluttered!
        let frect = Rect::from_min_max(
            Pos2::new(rect.left() + 8.0, rect.bottom() - footer_h),
            Pos2::new(rect.right() - 8.0, rect.bottom() - 4.0),
        );
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 10.0, frect.top()),
                Pos2::new(rect.right() - 10.0, frect.top()),
            ],
            Stroke::new(1.0_f32, with_alpha(theme.border, 0.65)),
        );
        let footer_specs: [(&str, &str, &str); 4] = [
            ("plus", "New Tab (Ctrl+T)", "newtab"),
            ("refresh", "Refresh (F5)", "reload"),
            ("shield", "Repair & Tools", "repair"),
            ("gear", "Settings", "settings"),
        ];
        let slot_w = frect.width() / 4.0;
        for (i, (ic, tip, key)) in footer_specs.iter().enumerate() {
            let sr = Rect::from_min_size(
                Pos2::new(frect.left() + i as f32 * slot_w, frect.top() + 2.0),
                Vec2::new(slot_w, frect.height() - 2.0),
            );
            let r = ui.interact(sr, ui.id().with(("mac_sb_foot", *ic)), Sense::click());
            if r.hovered() {
                ui.painter()
                    .rect_filled(sr.shrink(2.0), Rounding::same(6.0), theme.bg_hover);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            paint_toolbar_icon(
                ui.painter(),
                Rect::from_center_size(sr.center(), Vec2::splat(16.0)),
                ic,
                theme.text_muted,
            );
            if r.on_hover_text(*tip).clicked() {
                side_footer_act = Some(*key);
            }
        }
    }

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                if sidebar_row(
                    &ctx,
                    &mut app.assets,
                    ui,
                    "Home",
                    "home",
                    active_path == "Home",
                    item_r,
                    macos_mode,
                    &app.settings,
                    theme,
                )
                .clicked()
                {
                    navigate_to = Some("Home".to_string());
                }

                section_title(
                    ui,
                    if macos_mode {
                        "Favorites"
                    } else {
                        "QUICK ACCESS"
                    },
                    theme,
                );

                let f = app.folders.clone();
                let qa = [
                    ("Desktop", f.desktop.as_str(), "desktop"),
                    ("Downloads", f.downloads.as_str(), "downloads"),
                    ("Documents", f.documents.as_str(), "documents"),
                    ("Pictures", f.pictures.as_str(), "pictures"),
                    ("Music", f.music.as_str(), "music"),
                    ("Videos", f.videos.as_str(), "videos"),
                    ("Recycle Bin", f.recycle_path.as_str(), "recycle"),
                ];
                for (label, path, kind) in qa {
                    if path.is_empty() {
                        continue;
                    }
                    let is_act = active_path.eq_ignore_ascii_case(path);
                    if sidebar_row(
                        &ctx,
                        &mut app.assets,
                        ui,
                        label,
                        kind,
                        is_act,
                        item_r,
                        macos_mode,
                        &app.settings,
                        theme,
                    )
                    .clicked()
                    {
                        navigate_to = Some(path.to_string());
                    }
                }

                let pins = app.settings.pins.clone();
                for pin in &pins {
                    let is_act = active_path.eq_ignore_ascii_case(&pin.path);
                    let resp = sidebar_row(
                        &ctx,
                        &mut app.assets,
                        ui,
                        &pin.name,
                        "folder",
                        is_act,
                        item_r,
                        macos_mode,
                        &app.settings,
                        theme,
                    );
                    if resp.clicked() {
                        navigate_to = Some(pin.path.clone());
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Unpin from Quick Access").clicked() {
                            unpin_path = Some(pin.path.clone());
                            ui.close_menu();
                        }
                    });
                }

                section_title(
                    ui,
                    if macos_mode {
                        "Locations"
                    } else {
                        "DEVICES AND DRIVES"
                    },
                    theme,
                );

                let drives = app.drives.clone();
                for d in &drives {
                    let label = format!("{} ({})", d.label, d.letter);
                    let is_act = active_path.eq_ignore_ascii_case(&d.mounted);
                    if sidebar_row(
                        &ctx,
                        &mut app.assets,
                        ui,
                        &label,
                        "drive",
                        is_act,
                        item_r,
                        macos_mode,
                        &app.settings,
                        theme,
                    )
                    .clicked()
                    {
                        navigate_to = Some(d.mounted.clone());
                    }
                }
            });
    });

    if let Some(p) = navigate_to {
        app.go(&p, false);
    }
    if let Some(up) = unpin_path {
        app.settings.pins.retain(|x| x.path != up);
        app.save_settings();
        app.toast("Unpinned from Quick Access", false);
    }
    if let Some(act) = side_footer_act {
        match act {
            "newtab" => app.new_tab("Home"),
            "reload" => app.reload(),
            "repair" => app.open_repair_modal(),
            "settings" => app.settings_open = !app.settings_open,
            _ => {}
        }
    }
}

fn section_title(ui: &mut Ui, text: &str, theme: &ResolvedTheme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left() + 10.0, rect.bottom() - 5.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(10.5),
        with_alpha(theme.text_muted, 0.78),
    );
}

#[allow(clippy::too_many_arguments)]
fn sidebar_row(
    ctx: &egui::Context,
    assets: &mut crate::assets_cache::AssetsCache,
    ui: &mut Ui,
    label: &str,
    kind: &str,
    active: bool,
    item_r: f32,
    macos_mode: bool,
    settings: &crate::models::Settings,
    theme: &ResolvedTheme,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let hover_t = if resp.hovered() { 1.0 } else { 0.0 };

    if active {
        ui.painter()
            .rect_filled(rect, Rounding::same(item_r), theme.bg_selected);
        if macos_mode {
            // Subtle specular rim on active macOS Liquid Glass selection pill
            let rim = if theme.is_light {
                Color32::from_rgba_unmultiplied(0, 0, 0, 16)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 38)
            };
            ui.painter()
                .rect_stroke(rect, Rounding::same(item_r), Stroke::new(1.0_f32, rim));
        } else {
            let pill = Rect::from_center_size(
                Pos2::new(rect.left() + 3.0, rect.center().y),
                Vec2::new(3.0, 15.0),
            );
            ui.painter()
                .rect_filled(pill, Rounding::same(1.5), theme.accent);
        }
    } else if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            Rounding::same(item_r),
            with_alpha(theme.bg_hover, hover_t),
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Vec2::splat(17.0),
    );
    let has_custom_override = settings
        .ww_icons
        .get(kind)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if macos_mode && !has_custom_override && settings.icon_theme == "auto" {
        // Clean Apple macOS 26 monochrome outline sidebar icons (charcoal in Light, crisp light grey in Dark)
        let col = if kind == "folder" {
            theme.folder_color
        } else if theme.is_light {
            Color32::from_rgb(44, 45, 48)
        } else {
            Color32::from_rgb(226, 228, 233)
        };
        paint_glyph(ui.painter(), icon_rect, kind, col, 1.5);
    } else {
        paint_special_icon(ctx, assets, ui.painter(), icon_rect, kind, settings, theme);
    }

    let max_chars = ((rect.width() - 44.0) / 7.2).max(8.0) as usize;
    let display = if label.chars().count() > max_chars {
        format!(
            "{}...",
            label
                .chars()
                .take(max_chars.saturating_sub(2))
                .collect::<String>()
        )
    } else {
        label.to_string()
    };
    ui.painter().text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        display,
        FontId::proportional(12.5),
        if active {
            theme.text_main
        } else {
            with_alpha(theme.text_main, 0.90)
        },
    );
    resp
}
