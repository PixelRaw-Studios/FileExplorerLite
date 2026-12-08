use crate::app::FileExplorerApp;
use crate::models::{fmt_size, parent_of, DialogKind, PendingAction};
use crate::themes::ResolvedTheme;
use egui::{Align2, Color32, FontId, Pos2, Rect, Rounding, ScrollArea, Stroke, TextEdit, Vec2};

pub fn draw_modals_and_overlays(
    app: &mut FileExplorerApp,
    ctx: &egui::Context,
    theme: &ResolvedTheme,
) {
    draw_text_viewer(app, ctx, theme);
    draw_properties_modal(app, ctx, theme);
    draw_repair_modal(app, ctx, theme);
    draw_big_files_modal(app, ctx, theme);
    draw_dialog_modal(app, ctx, theme);
    draw_progress_hud(app, ctx, theme);
    draw_toasts(app, ctx, theme);
}

fn draw_text_viewer(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    if !app.text_viewer.open {
        return;
    }
    let mut close = false;
    let mut open_ext = false;
    let mut copy_all = false;
    let screen = ctx.screen_rect();

    egui::Window::new(format!("Text Viewer - {}", app.text_viewer.title))
        .collapsible(false)
        .resizable(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size(Vec2::new(
            (screen.width() * 0.82).min(960.0),
            (screen.height() * 0.80).min(680.0),
        ))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(10.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&app.text_viewer.path)
                        .size(11.5)
                        .color(theme.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Close").color(Color32::WHITE))
                                .fill(Color32::from_rgb(232, 17, 35)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                    if ui.button("Open externally").clicked() {
                        open_ext = true;
                    }
                    if ui.button("Copy all").clicked() {
                        copy_all = true;
                    }
                });
            });
            ui.separator();

            if app.text_viewer.loading {
                ui.centered_and_justified(|ui| {
                    ui.label("Loading file...");
                });
            } else {
                egui::Frame::none()
                    .fill(theme.bg_viewer)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ScrollArea::both()
                            .id_salt("text_viewer_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let mut display = app.text_viewer.content.as_str();
                                ui.add(
                                    TextEdit::multiline(&mut display)
                                        .font(FontId::monospace(12.5))
                                        .desired_width(f32::INFINITY)
                                        .frame(false)
                                        .text_color(theme.text_main),
                                );
                            });
                    });
            }
        });

    if copy_all {
        ctx.copy_text(app.text_viewer.content.clone());
        app.toast("Text copied to clipboard", false);
    }
    if open_ext {
        if let Err(e) = crate::fs_ops::open_default(&app.text_viewer.path) {
            app.toast(e, true);
        }
    }
    if close {
        app.text_viewer.open = false;
        app.text_viewer.content.clear();
    }
}

fn draw_properties_modal(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    let Some(props) = app.properties.clone() else {
        return;
    };
    let mut close = false;

    egui::Window::new("Properties")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(430.0)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::same(18.0)),
        )
        .show(ctx, |ui| {
            ui.set_min_width(390.0);
            ui.label(
                egui::RichText::new(&props.name)
                    .size(14.5)
                    .strong()
                    .color(theme.text_main),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            egui::Grid::new("props_grid")
                .num_columns(2)
                .spacing([18.0, 9.0])
                .show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.label(egui::RichText::new(k).color(theme.text_muted));
                        ui.label(egui::RichText::new(v).color(theme.text_main));
                        ui.end_row();
                    };
                    row(ui, "Type:", props.type_label.clone());
                    row(ui, "Location:", props.location.clone());
                    if props.loading {
                        row(ui, "Size:", "Calculating...".into());
                        row(ui, "Size on disk:", "Calculating...".into());
                        row(ui, "Contains:", "Calculating...".into());
                        row(ui, "Created:", "Calculating...".into());
                        row(ui, "Modified:", "Calculating...".into());
                    } else {
                        let sz = format!(
                            "{} bytes ({}){}",
                            props.size,
                            fmt_size(props.size),
                            if props.partial { " - partial" } else { "" }
                        );
                        row(ui, "Size:", sz);
                        row(
                            ui,
                            "Size on disk:",
                            format!("{} (approx.)", fmt_size(props.size_on_disk)),
                        );
                        row(
                            ui,
                            "Contains:",
                            if props.is_dir {
                                format!("{} files, {} folders", props.files, props.folders)
                            } else {
                                "-".into()
                            },
                        );
                        row(ui, "Created:", props.created.clone());
                        row(ui, "Modified:", props.modified.clone());
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized([76.0, 28.0], egui::Button::new("OK"))
                    .clicked()
                {
                    close = true;
                }
            });
        });

    if close {
        app.properties = None;
    }
}

fn draw_repair_modal(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    if !app.repair_open {
        return;
    }

    let mut close = false;
    let mut run_all = false;
    let mut cancel_rp = false;
    let mut single_task: Option<&'static str> = None;
    let mut run_big_files = false;
    let mut want_elevate = false;

    egui::Window::new("Repair & Tools")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(630.0, 560.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(10.0)),
        )
        .show(ctx, |ui| {
            // Admin banner
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 38))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(245, 158, 11, 140),
                ))
                .rounding(Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let msg = if app.is_admin {
                            "Running as administrator - all repairs available."
                        } else {
                            "Not running as administrator. SFC and Check Disk need it."
                        };
                        ui.label(egui::RichText::new(msg).size(12.0).color(theme.text_main));
                        if !app.is_admin {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Restart as administrator").clicked() {
                                        want_elevate = true;
                                    }
                                },
                            );
                        }
                    });
                });

            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Repair All")
                    .strong()
                    .color(theme.text_main),
            );
            ui.checkbox(&mut app.rp_settings, "Check & repair this app's settings");
            ui.checkbox(&mut app.rp_temp, "Clean temporary files (older than 1 day)");
            ui.checkbox(
                &mut app.rp_usb,
                "Fix USB shortcut-virus damage on all removable drives",
            );
            ui.checkbox(
                &mut app.rp_icon,
                "Rebuild icon & thumbnail cache (restarts Explorer)",
            );
            ui.checkbox(
                &mut app.rp_sfc,
                "Repair Windows system files (SFC /scannow - Admin)",
            );
            ui.checkbox(
                &mut app.rp_chk,
                "Scan all fixed drives for disk errors (read-only - Admin)",
            );

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !app.repair_running,
                        egui::Button::new(
                            egui::RichText::new("Run Repair All").color(theme.on_accent),
                        )
                        .fill(theme.accent),
                    )
                    .clicked()
                {
                    run_all = true;
                }
                if ui
                    .add_enabled(app.repair_running, egui::Button::new("Stop"))
                    .clicked()
                {
                    cancel_rp = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });

            ui.separator();
            ui.label(
                egui::RichText::new("Single repairs")
                    .strong()
                    .color(theme.text_main),
            );

            // Target selector
            let mut targets: Vec<(String, String)> = app
                .drives
                .iter()
                .map(|d| {
                    let lbl = format!(
                        "{} {}{}",
                        d.letter,
                        d.label,
                        if d.drive_type == 2 {
                            " (removable)"
                        } else {
                            ""
                        }
                    );
                    (d.mounted.clone(), lbl)
                })
                .collect();
            if let Some(t) = app.active_tab() {
                if t.path != "Home" && !t.recycle {
                    targets.push((t.path.clone(), format!("Current folder: {}", t.path)));
                }
            }
            if app.rp_target.is_empty() && !targets.is_empty() {
                app.rp_target = targets[0].0.clone();
            }
            let cur_lbl = targets
                .iter()
                .find(|(p, _)| *p == app.rp_target)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| app.rp_target.clone());
            egui::ComboBox::from_id_salt("rp_target_combo")
                .selected_text(cur_lbl)
                .width(590.0)
                .show_ui(ui, |ui| {
                    for (p, l) in &targets {
                        ui.selectable_value(&mut app.rp_target, p.clone(), l);
                    }
                });

            ui.horizontal_wrapped(|ui| {
                if ui.button("Scan shortcuts").clicked() {
                    single_task = Some("lnkscan");
                }
                if ui.button("Clean shortcut virus").clicked() {
                    single_task = Some("lnkclean");
                }
                if ui.button("Unhide files").clicked() {
                    single_task = Some("unhide");
                }
                if ui.button("Check disk (scan)").clicked() {
                    single_task = Some("chkscan");
                }
                if ui.button("Check disk (repair)").clicked() {
                    single_task = Some("chkfix");
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Clean temp").clicked() {
                    single_task = Some("temp");
                }
                if ui.button("Rebuild icon cache").clicked() {
                    single_task = Some("iconcache");
                }
                if ui.button("System File Checker").clicked() {
                    single_task = Some("sfc");
                }
                if ui.button("Find largest files here").clicked() {
                    run_big_files = true;
                }
            });

            ui.separator();
            ui.label(egui::RichText::new("Log").strong().color(theme.text_main));
            egui::Frame::none()
                .fill(theme.bg_viewer)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("rp_log_scroll")
                        .stick_to_bottom(true)
                        .max_height(155.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let log_txt = app.repair_log.join("\n");
                            ui.label(
                                egui::RichText::new(if log_txt.is_empty() {
                                    "Ready."
                                } else {
                                    &log_txt
                                })
                                .font(FontId::monospace(11.5))
                                .color(theme.text_main),
                            );
                        });
                });
        });

    if close {
        app.repair_open = false;
    }
    if run_all {
        app.trigger_repair_all();
    }
    if cancel_rp {
        app.cancel_repair();
    }
    if let Some(k) = single_task {
        app.trigger_single_repair(k);
    }
    if run_big_files {
        app.start_big_files();
    }
    if want_elevate {
        app.open_confirm(
            "Restart File Explorer Lite as administrator? Windows will ask for permission.".into(),
            false,
            "Restart",
            PendingAction::Elevate,
        );
    }
}

fn draw_big_files_modal(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    if !app.big_files_open {
        return;
    }
    let mut close = false;
    let mut jump_to: Option<String> = None;

    egui::Window::new(format!("Largest files in {}", app.big_files_root))
        .collapsible(false)
        .resizable(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size(Vec2::new(620.0, 440.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(10.0)),
        )
        .show(ctx, |ui| {
            if app.big_files_loading {
                ui.label("Scanning (up to 25 seconds)...");
            } else if app.big_files.is_empty() {
                ui.label("No files found.");
            } else {
                ScrollArea::vertical()
                    .id_salt("big_files_scroll")
                    .max_height(350.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for f in &app.big_files {
                            let resp = ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&f.name)
                                            .strong()
                                            .color(theme.text_main),
                                    );
                                    ui.label(
                                        egui::RichText::new(&f.path)
                                            .size(10.5)
                                            .color(theme.text_muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(fmt_size(f.size))
                                                .color(theme.accent),
                                        );
                                    },
                                );
                            });
                            if resp.response.interact(egui::Sense::click()).clicked() {
                                jump_to = Some(f.path.clone());
                            }
                            ui.separator();
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "{} files scanned{}",
                                app.big_files_scanned,
                                if app.big_files_complete {
                                    ""
                                } else {
                                    " (stopped early)"
                                }
                            ))
                            .size(11.5)
                            .color(theme.text_muted),
                        );
                    });
            }
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });

    if close {
        app.big_files_open = false;
    }
    if let Some(p) = jump_to {
        app.big_files_open = false;
        app.repair_open = false;
        let par = parent_of(&p);
        app.pending_reveal = Some(p);
        app.go(&par, false);
    }
}

fn draw_dialog_modal(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    let Some(mut dlg) = app.dialog.clone() else {
        return;
    };
    let mut confirmed = false;
    let mut cancelled = false;

    let title = match &dlg {
        DialogKind::Confirm { .. } => "Confirm".to_string(),
        DialogKind::Prompt { title, .. } => title.clone(),
    };

    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(410.0, 140.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .rounding(Rounding::same(10.0)),
        )
        .show(ctx, |ui| match &mut dlg {
            DialogKind::Confirm {
                message,
                danger,
                ok_label,
                ..
            } => {
                ui.label(egui::RichText::new(message.as_str()).color(theme.text_main));
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let fill = if *danger {
                        Color32::from_rgb(196, 43, 28)
                    } else {
                        theme.accent
                    };
                    let tc = if *danger {
                        Color32::WHITE
                    } else {
                        theme.on_accent
                    };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(ok_label.as_str()).color(tc))
                                .fill(fill),
                        )
                        .clicked()
                    {
                        confirmed = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancelled = true;
                    }
                });
            }
            DialogKind::Prompt {
                value, select_base, ..
            } => {
                let mut out = TextEdit::singleline(value).desired_width(380.0).show(ui);
                let resp = out.response.clone();
                if !resp.has_focus() {
                    resp.request_focus();
                    if *select_base {
                        let end_chars = match value.rfind('.') {
                            Some(dot) if dot > 0 => value[..dot].chars().count(),
                            _ => value.chars().count(),
                        };
                        let range = egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(end_chars),
                        );
                        out.state.cursor.set_char_range(Some(range));
                        out.state.store(ui.ctx(), resp.id);
                    }
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirmed = true;
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("OK").color(theme.on_accent))
                                .fill(theme.accent),
                        )
                        .clicked()
                    {
                        confirmed = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancelled = true;
                    }
                });
            }
        });

    if ui_esc_pressed(ctx) {
        cancelled = true;
    }

    if confirmed {
        app.dialog = None;
        app.execute_dialog_confirm(dlg);
    } else if cancelled {
        app.dialog = None;
    } else {
        app.dialog = Some(dlg);
    }
}

fn ui_esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

fn draw_progress_hud(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    if !app.op_progress.active {
        return;
    }
    let screen = ctx.screen_rect();
    let hud_w = 340.0;
    let pos = Pos2::new(
        (screen.right() - hud_w - 22.0).max(12.0),
        (screen.bottom() - 194.0).max(12.0),
    );
    egui::Area::new(egui::Id::new("op_progress_hud"))
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(theme.bg_panel)
                .stroke(Stroke::new(1.2_f32, theme.accent))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_width(hud_w - 28.0);
                    let inner_w = hud_w - 28.0;

                    // Header row: Operation title + live speed + percentage
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&app.op_progress.title)
                                .strong()
                                .size(13.0)
                                .color(theme.text_main),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{}%", app.op_progress.pct))
                                    .strong()
                                    .size(13.0)
                                    .color(theme.accent),
                            );
                            if !app.op_progress.speed_label.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}  •",
                                        app.op_progress.speed_label
                                    ))
                                    .size(12.0)
                                    .color(theme.text_main),
                                );
                            }
                        });
                    });

                    ui.add_space(4.0);
                    // Progress bar
                    let (bar_r, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 6.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(bar_r, Rounding::same(3.0), theme.track);
                    let w = bar_r.width() * (app.op_progress.pct as f32 / 100.0);
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_r.min, Vec2::new(w, 6.0)),
                        Rounding::same(3.0),
                        theme.accent,
                    );

                    ui.add_space(6.0);
                    // Real-time Speed Graph (Windows 11-style sparkline + translucent area fill)
                    let (g_rect, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 58.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(g_rect, Rounding::same(6.0), theme.bg_input);
                    painter.rect_stroke(
                        g_rect,
                        Rounding::same(6.0),
                        Stroke::new(1.0_f32, theme.border),
                    );

                    // Subtle horizontal grid lines
                    let grid_col = crate::themes::with_alpha(theme.text_muted, 0.16);
                    for frac in [0.33_f32, 0.66_f32] {
                        let gy = g_rect.top() + g_rect.height() * frac;
                        painter.line_segment(
                            [
                                Pos2::new(g_rect.left() + 1.0, gy),
                                Pos2::new(g_rect.right() - 1.0, gy),
                            ],
                            Stroke::new(1.0_f32, grid_col),
                        );
                    }

                    let samples = &app.op_progress.speed_samples;
                    if !samples.is_empty() {
                        let peak = app.op_progress.speed_peak.max(1.0);
                        let pad_x = 4.0;
                        let pad_y = 6.0;
                        let plot_w = (g_rect.width() - pad_x * 2.0).max(1.0);
                        let plot_h = (g_rect.height() - pad_y * 2.0).max(1.0);
                        let n = samples.len();
                        let max_slots = 48usize;
                        let mut pts: Vec<Pos2> = Vec::with_capacity(n);
                        for (i, &val) in samples.iter().enumerate() {
                            let fx = if n == 1 {
                                1.0
                            } else {
                                let denom = (max_slots - 1).min(n.max(8) - 1) as f32;
                                (i as f32 / denom.max(1.0)).clamp(0.0, 1.0)
                            };
                            let fy = (val / peak).clamp(0.0, 1.0);
                            pts.push(Pos2::new(
                                g_rect.left() + pad_x + fx * plot_w,
                                g_rect.bottom() - pad_y - fy * plot_h,
                            ));
                        }

                        // Translucent filled area under the speed curve
                        if pts.len() >= 2 {
                            let fill_col = crate::themes::with_alpha(theme.accent, 0.24);
                            let base_y = g_rect.bottom() - 2.0;
                            let mut mesh = egui::Mesh::default();
                            for w2 in pts.windows(2) {
                                let p0 = w2[0];
                                let p1 = w2[1];
                                let b0 = Pos2::new(p0.x, base_y);
                                let b1 = Pos2::new(p1.x, base_y);
                                let idx = mesh.vertices.len() as u32;
                                for p in [p0, p1, b1, b0] {
                                    mesh.vertices.push(egui::epaint::Vertex {
                                        pos: p,
                                        uv: egui::epaint::WHITE_UV,
                                        color: fill_col,
                                    });
                                }
                                mesh.add_triangle(idx, idx + 1, idx + 2);
                                mesh.add_triangle(idx, idx + 2, idx + 3);
                            }
                            painter.add(egui::Shape::mesh(mesh));
                            painter.add(egui::Shape::line(
                                pts.clone(),
                                Stroke::new(1.8_f32, theme.accent),
                            ));
                        }
                        if let Some(&last_pt) = pts.last() {
                            painter.circle_filled(last_pt, 3.0, theme.accent);
                        }

                        // Tiny peak label in top-left of graph
                        let peak_txt = if app.op_progress.speed_is_items {
                            format!("Peak: {:.0} items/s", peak)
                        } else {
                            format!("Peak: {}/s", fmt_size(peak as u64))
                        };
                        painter.text(
                            Pos2::new(g_rect.left() + 6.0, g_rect.top() + 4.0),
                            Align2::LEFT_TOP,
                            peak_txt,
                            egui::FontId::proportional(9.5),
                            theme.text_muted,
                        );
                    } else {
                        painter.text(
                            g_rect.center(),
                            Align2::CENTER_CENTER,
                            "Measuring speed...",
                            egui::FontId::proportional(10.5),
                            theme.text_muted,
                        );
                    }

                    ui.add_space(5.0);
                    // Footer row: current file + Cancel button
                    ui.horizontal(|ui| {
                        let detail_clip: String = app.op_progress.detail.chars().take(34).collect();
                        ui.label(
                            egui::RichText::new(detail_clip)
                                .size(11.0)
                                .color(theme.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Cancel").clicked() {
                                app.cancel_current_op();
                            }
                        });
                    });
                });
        });
}

fn draw_toasts(app: &mut FileExplorerApp, ctx: &egui::Context, theme: &ResolvedTheme) {
    app.toasts
        .retain(|t| t.created.elapsed().as_secs_f32() < t.duration_secs);
    if app.toasts.is_empty() {
        return;
    }
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("toast_overlay"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -34.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_max_width((screen.width() - 40.0).min(540.0));
            for t in &app.toasts {
                let border_col = if t.is_error {
                    Color32::from_rgb(232, 17, 35)
                } else {
                    theme.accent
                };
                egui::Frame::none()
                    .fill(theme.bg_panel)
                    .stroke(Stroke::new(1.5_f32, border_col))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&t.message)
                                .size(12.5)
                                .color(theme.text_main),
                        );
                    });
                ui.add_space(4.0);
            }
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}
