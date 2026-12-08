use crate::app::FileExplorerApp;
use crate::icons::paint_home_icon;
use crate::models::fmt_size;
use crate::themes::{mix, with_alpha, ResolvedTheme};
use crate::ui::background::{concentric_radii, paint_neon_glow_rect, paint_rounded_backdrop_blur};
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2,
};

pub fn draw_home_dashboard(app: &mut FileExplorerApp, ui: &mut Ui, theme: &ResolvedTheme) {
    let mut navigate_to: Option<String> = None;
    let mut unpin_path: Option<String> = None;
    let ctx = ui.ctx().clone();
    let screen_rect = ctx.screen_rect();
    let blurred_tex = app.assets.bg_blurred.as_ref().map(|h| h.id());
    let card_op = app.settings.card_opacity.clamp(0.0, 1.0);
    let card_bl = app.settings.card_blur.clamp(0.0, 1.0);
    let (_, card_r, _, _) = concentric_radii(theme);
    let tile_r = Rounding::same(card_r);

    let icon_sz: f32 = match app.settings.home_size.as_str() {
        "small" => 40.0,
        "large" => 68.0,
        _ => 52.0,
    };

    ScrollArea::vertical()
        .id_salt("home_dashboard_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Quick access")
                    .size(15.0)
                    .strong()
                    .color(theme.text_main),
            );
            ui.add_space(12.0);

            let f = app.folders.clone();
            let mut tiles: Vec<(String, String, String, bool)> = vec![
                ("Desktop".into(), f.desktop, "desktop".into(), false),
                ("Downloads".into(), f.downloads, "downloads".into(), false),
                ("Documents".into(), f.documents, "documents".into(), false),
                ("Pictures".into(), f.pictures, "pictures".into(), false),
                ("Music".into(), f.music, "music".into(), false),
                ("Videos".into(), f.videos, "videos".into(), false),
                (
                    "Recycle Bin".into(),
                    f.recycle_path,
                    "recycle".into(),
                    false,
                ),
            ];
            for p in &app.settings.pins {
                tiles.push((p.name.clone(), p.path.clone(), "folder".into(), true));
            }

            let tile_w = (icon_sz + 92.0).max(144.0);
            let tile_h = icon_sz + 56.0;
            let avail_w = ui.available_width().max(tile_w);
            let cols = ((avail_w + 14.0) / (tile_w + 14.0)).floor().max(1.0) as usize;

            for chunk in tiles.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (label, path, kind, is_pin) in chunk {
                        let (base_rect, resp) =
                            ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                        let ht = if resp.hovered() { 1.0 } else { 0.0 };
                        // Smooth subtle hover lift (-2px)
                        let rect = base_rect.translate(Vec2::new(0.0, -2.0 * ht));

                        if !theme.perf_mode && card_op > 0.05 {
                            let sh = rect.translate(Vec2::new(0.0, 2.5 + ht * 2.0));
                            let sh_a = ((22.0 + ht * 16.0) * card_op.max(0.25)) as u8;
                            ui.painter().rect_filled(
                                sh,
                                tile_r,
                                Color32::from_rgba_unmultiplied(0, 0, 0, sh_a),
                            );
                        }

                        if !theme.perf_mode && card_bl > 0.01 {
                            if let Some(tex) = blurred_tex {
                                paint_rounded_backdrop_blur(
                                    ui.painter(),
                                    rect,
                                    tile_r,
                                    screen_rect,
                                    tex,
                                    with_alpha(Color32::WHITE, card_bl),
                                );
                            }
                        }

                        let base_rgb = if theme.is_light {
                            mix(Color32::from_rgb(248, 250, 252), Color32::WHITE, ht)
                        } else {
                            mix(
                                Color32::from_rgb(38, 40, 46),
                                Color32::from_rgb(56, 59, 68),
                                ht,
                            )
                        };
                        let fill = with_alpha(base_rgb, (card_op + ht * 0.12).clamp(0.0, 1.0));
                        ui.painter().rect_filled(rect, tile_r, fill);

                        let base_border = if theme.is_liquid {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 76)
                        } else if theme.is_light {
                            Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                        };
                        let hairline = mix(base_border, with_alpha(theme.accent, 0.65), ht);
                        ui.painter()
                            .rect_stroke(rect, tile_r, Stroke::new(1.0_f32, hairline));

                        if ht > 0.05 && theme.is_neon && !theme.perf_mode {
                            paint_neon_glow_rect(
                                ui.painter(),
                                rect,
                                tile_r,
                                theme.folder_color,
                                theme.neon_glow * 0.8 * ht,
                                false,
                            );
                        }

                        let ic_rect = Rect::from_center_size(
                            Pos2::new(rect.center().x, rect.top() + 16.0 + icon_sz * 0.5),
                            Vec2::splat(icon_sz),
                        );
                        paint_home_icon(
                            &ctx,
                            &mut app.assets,
                            ui.painter(),
                            ic_rect,
                            kind,
                            &app.settings.home_style,
                            &app.settings,
                            theme,
                        );

                        ui.painter().text(
                            Pos2::new(rect.center().x, rect.bottom() - 17.0),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(12.5),
                            theme.text_main,
                        );

                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() && !path.is_empty() {
                            navigate_to = Some(path.clone());
                        }
                        if *is_pin {
                            resp.context_menu(|ui| {
                                if ui.button("Unpin from Quick Access").clicked() {
                                    unpin_path = Some(path.clone());
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                });
                ui.add_space(14.0);
            }

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("Devices and drives")
                    .size(15.0)
                    .strong()
                    .color(theme.text_main),
            );
            ui.add_space(12.0);

            if app.drives.is_empty() {
                ui.label(
                    egui::RichText::new("Looking for drives...")
                        .size(13.0)
                        .color(theme.text_muted),
                );
            } else {
                let card_w = 268.0f32;
                let card_h = 82.0f32;
                let dcols = ((avail_w + 14.0) / (card_w + 14.0)).floor().max(1.0) as usize;
                let drives = app.drives.clone();

                for chunk in drives.chunks(dcols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        for d in chunk {
                            let (base_rect, resp) =
                                ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                            let ht = if resp.hovered() { 1.0 } else { 0.0 };
                            let rect = base_rect.translate(Vec2::new(0.0, -2.0 * ht));

                            if !theme.perf_mode && card_op > 0.05 {
                                let sh = rect.translate(Vec2::new(0.0, 2.5 + ht * 2.0));
                                let sh_a = ((22.0 + ht * 16.0) * card_op.max(0.25)) as u8;
                                ui.painter().rect_filled(
                                    sh,
                                    tile_r,
                                    Color32::from_rgba_unmultiplied(0, 0, 0, sh_a),
                                );
                            }

                            if !theme.perf_mode && card_bl > 0.01 {
                                if let Some(tex) = blurred_tex {
                                    paint_rounded_backdrop_blur(
                                        ui.painter(),
                                        rect,
                                        tile_r,
                                        screen_rect,
                                        tex,
                                        with_alpha(Color32::WHITE, card_bl),
                                    );
                                }
                            }

                            let base_rgb = if theme.is_light {
                                mix(Color32::from_rgb(248, 250, 252), Color32::WHITE, ht)
                            } else {
                                mix(
                                    Color32::from_rgb(38, 40, 46),
                                    Color32::from_rgb(56, 59, 68),
                                    ht,
                                )
                            };
                            let fill = with_alpha(base_rgb, (card_op + ht * 0.12).clamp(0.0, 1.0));
                            ui.painter().rect_filled(rect, tile_r, fill);

                            let base_border = if theme.is_liquid {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 76)
                            } else if theme.is_light {
                                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                            };
                            let hairline = mix(base_border, with_alpha(theme.accent, 0.65), ht);
                            ui.painter()
                                .rect_stroke(rect, tile_r, Stroke::new(1.0_f32, hairline));

                            if ht > 0.05 && theme.is_neon && !theme.perf_mode {
                                paint_neon_glow_rect(
                                    ui.painter(),
                                    rect,
                                    tile_r,
                                    theme.accent,
                                    theme.neon_glow * 0.8 * ht,
                                    false,
                                );
                            }

                            let ic_rect = Rect::from_center_size(
                                Pos2::new(rect.left() + 36.0, rect.center().y),
                                Vec2::splat(42.0),
                            );
                            paint_home_icon(
                                &ctx,
                                &mut app.assets,
                                ui.painter(),
                                ic_rect,
                                "drive",
                                &app.settings.home_style,
                                &app.settings,
                                theme,
                            );

                            let text_x = rect.left() + 68.0;
                            let info_w = (rect.right() - text_x - 14.0).max(60.0);
                            ui.painter().text(
                                Pos2::new(text_x, rect.top() + 21.0),
                                Align2::LEFT_CENTER,
                                format!("{} ({})", d.label, d.letter),
                                FontId::proportional(13.0),
                                theme.text_main,
                            );

                            let used_ratio = if d.total > 0 {
                                ((d.total.saturating_sub(d.free)) as f32 / d.total as f32)
                                    .clamp(0.0, 1.0)
                            } else {
                                0.0
                            };

                            let bar_rect = Rect::from_min_size(
                                Pos2::new(text_x, rect.top() + 37.0),
                                Vec2::new(info_w, 7.0),
                            );
                            ui.painter()
                                .rect_filled(bar_rect, Rounding::same(3.5), theme.track);
                            if used_ratio > 0.0 {
                                let fill_col = if used_ratio > 0.90 {
                                    Color32::from_rgb(239, 68, 68)
                                } else {
                                    theme.accent
                                };
                                let fill_rect = Rect::from_min_size(
                                    bar_rect.min,
                                    Vec2::new((info_w * used_ratio).max(6.0), 7.0),
                                );
                                ui.painter()
                                    .rect_filled(fill_rect, Rounding::same(3.5), fill_col);
                            }

                            let cap_text = if d.total > 0 {
                                format!(
                                    "{} free of {}  ({:.0}%)",
                                    fmt_size(d.free),
                                    fmt_size(d.total),
                                    used_ratio * 100.0
                                )
                            } else if app.drives_complete {
                                "Size not available".to_string()
                            } else {
                                "Reading disk info...".to_string()
                            };
                            ui.painter().text(
                                Pos2::new(text_x, rect.top() + 58.0),
                                Align2::LEFT_CENTER,
                                cap_text,
                                FontId::proportional(11.2),
                                theme.text_muted,
                            );

                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                navigate_to = Some(d.mounted.clone());
                            }
                        }
                    });
                    ui.add_space(14.0);
                }
            }
        });

    if let Some(p) = navigate_to {
        app.go(&p, false);
    }
    if let Some(up) = unpin_path {
        app.settings.pins.retain(|x| x.path != up);
        app.save_settings();
        app.toast("Unpinned from Quick Access", false);
    }
}
