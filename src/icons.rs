use crate::assets_cache::AssetsCache;
use crate::models::{FileEntry, Settings};
use crate::themes::{
    default_ext_color, hash_ext_color, home_kind_color, mix, parse_hex, with_alpha, ResolvedTheme,
};
use egui::{
    Align2, Color32, Context, FontId, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke,
    TextureId, Vec2,
};

/// Paint a crisp toolbar vector icon inside `rect`.
pub fn paint_toolbar_icon(painter: &Painter, rect: Rect, kind: &str, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.36;
    let stroke = Stroke::new(1.8_f32, color);

    match kind {
        "back" => {
            painter.line_segment([Pos2::new(c.x + r, c.y), Pos2::new(c.x - r, c.y)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.15, c.y - r * 0.7),
                    Pos2::new(c.x - r, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.15, c.y + r * 0.7),
                    Pos2::new(c.x - r, c.y),
                ],
                stroke,
            );
        }
        "fwd" => {
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.15, c.y - r * 0.7),
                    Pos2::new(c.x + r, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.15, c.y + r * 0.7),
                    Pos2::new(c.x + r, c.y),
                ],
                stroke,
            );
        }
        "up" => {
            painter.line_segment([Pos2::new(c.x, c.y + r), Pos2::new(c.x, c.y - r)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.7, c.y - r * 0.15),
                    Pos2::new(c.x, c.y - r),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.7, c.y - r * 0.15),
                    Pos2::new(c.x, c.y - r),
                ],
                stroke,
            );
        }
        "refresh" => {
            let mut pts = Vec::with_capacity(18);
            for i in 0..=16 {
                let ang = -0.5 + (i as f32 / 16.0) * std::f32::consts::PI * 1.65;
                pts.push(Pos2::new(
                    c.x + ang.cos() * r * 0.85,
                    c.y + ang.sin() * r * 0.85,
                ));
            }
            painter.add(Shape::line(pts, stroke));
            let tip = Pos2::new(
                c.x + (-0.5f32).cos() * r * 0.85,
                c.y + (-0.5f32).sin() * r * 0.85,
            );
            painter.line_segment([tip, Pos2::new(tip.x, tip.y - r * 0.55)], stroke);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.55, tip.y)], stroke);
        }
        "search" => {
            let sc = Pos2::new(c.x - r * 0.18, c.y - r * 0.18);
            painter.circle_stroke(sc, r * 0.65, stroke);
            painter.line_segment(
                [
                    Pos2::new(sc.x + r * 0.45, sc.y + r * 0.45),
                    Pos2::new(c.x + r, c.y + r),
                ],
                stroke,
            );
        }
        "grid" => {
            let g = r * 0.78;
            let s = r * 0.62;
            for (dx, dy) in [
                (-g, -g),
                (g * 0.15, -g),
                (-g, g * 0.15),
                (g * 0.15, g * 0.15),
            ] {
                painter.rect_stroke(
                    Rect::from_min_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(s)),
                    Rounding::same(1.5),
                    stroke,
                );
            }
        }
        "list" => {
            for dy in [-r * 0.65, 0.0, r * 0.65] {
                painter.circle_filled(Pos2::new(c.x - r * 0.75, c.y + dy), 1.4, color);
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.35, c.y + dy),
                        Pos2::new(c.x + r * 0.9, c.y + dy),
                    ],
                    stroke,
                );
            }
        }
        "columns" => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.85, r * 1.55));
            painter.rect_stroke(box_r, Rounding::same(2.0), Stroke::new(1.5_f32, color));
            let x1 = box_r.left() + box_r.width() / 3.0;
            let x2 = box_r.left() + box_r.width() * 2.0 / 3.0;
            painter.line_segment(
                [Pos2::new(x1, box_r.top()), Pos2::new(x1, box_r.bottom())],
                Stroke::new(1.4_f32, color),
            );
            painter.line_segment(
                [Pos2::new(x2, box_r.top()), Pos2::new(x2, box_r.bottom())],
                Stroke::new(1.4_f32, color),
            );
        }
        "tiles" => {
            for dy in [-r * 0.48, r * 0.48] {
                let sq = Rect::from_center_size(
                    Pos2::new(c.x - r * 0.56, c.y + dy),
                    Vec2::splat(r * 0.62),
                );
                painter.rect_stroke(sq, Rounding::same(1.5), Stroke::new(1.4_f32, color));
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.05, c.y + dy - r * 0.14),
                        Pos2::new(c.x + r * 0.88, c.y + dy - r * 0.14),
                    ],
                    Stroke::new(1.5_f32, color),
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.05, c.y + dy + r * 0.18),
                        Pos2::new(c.x + r * 0.56, c.y + dy + r * 0.18),
                    ],
                    Stroke::new(1.3_f32, color),
                );
            }
        }
        "shield" => {
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + r * 0.85, c.y - r * 0.58),
                Pos2::new(c.x + r * 0.75, c.y + r * 0.25),
                Pos2::new(c.x, c.y + r),
                Pos2::new(c.x - r * 0.75, c.y + r * 0.25),
                Pos2::new(c.x - r * 0.85, c.y - r * 0.58),
            ];
            painter.add(Shape::closed_line(pts, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.32, c.y),
                    Pos2::new(c.x - r * 0.05, c.y + r * 0.3),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.05, c.y + r * 0.3),
                    Pos2::new(c.x + r * 0.42, c.y - r * 0.28),
                ],
                stroke,
            );
        }
        "gear" => {
            painter.circle_stroke(c, r * 0.38, stroke);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(c.x + ang.cos() * r * 0.62, c.y + ang.sin() * r * 0.62);
                let p2 = Pos2::new(c.x + ang.cos() * r * 0.96, c.y + ang.sin() * r * 0.96);
                painter.line_segment([p1, p2], stroke);
            }
        }
        "plus" => {
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.8), Pos2::new(c.x, c.y + r * 0.8)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.8, c.y), Pos2::new(c.x + r * 0.8, c.y)],
                stroke,
            );
        }
        _ => {}
    }
}

/// Paint a crisp outline glyph (used inside Home tiles and sidebar icons).
pub fn paint_glyph(painter: &Painter, rect: Rect, kind: &str, color: Color32, stroke_w: f32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let st = Stroke::new(stroke_w, color);

    match kind {
        "home" => {
            // Modern crisp outline Home icon (SF Symbols / Win11 Fluent style)
            let roof = vec![
                Pos2::new(c.x - r * 0.95, c.y - r * 0.05),
                Pos2::new(c.x, c.y - r * 0.92),
                Pos2::new(c.x + r * 0.95, c.y - r * 0.05),
            ];
            painter.add(Shape::line(roof, st));
            // House walls + rounded base
            let walls = vec![
                Pos2::new(c.x - r * 0.68, c.y - r * 0.15),
                Pos2::new(c.x - r * 0.68, c.y + r * 0.80),
                Pos2::new(c.x + r * 0.68, c.y + r * 0.80),
                Pos2::new(c.x + r * 0.68, c.y - r * 0.15),
            ];
            painter.add(Shape::line(walls, st));
            // Clean centered doorway
            let door = Rect::from_min_max(
                Pos2::new(c.x - r * 0.24, c.y + r * 0.22),
                Pos2::new(c.x + r * 0.24, c.y + r * 0.80),
            );
            painter.rect_stroke(
                door,
                Rounding {
                    nw: r * 0.16,
                    ne: r * 0.16,
                    sw: 0.0,
                    se: 0.0,
                },
                Stroke::new((stroke_w * 0.85).max(1.1), color),
            );
        }
        "desktop" => {
            let mon =
                Rect::from_center_size(Pos2::new(c.x, c.y - r * 0.2), Vec2::new(r * 1.8, r * 1.2));
            painter.rect_stroke(mon, Rounding::same(2.0), st);
            painter.line_segment(
                [Pos2::new(c.x, mon.bottom()), Pos2::new(c.x, c.y + r * 0.85)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.5, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.5, c.y + r * 0.85),
                ],
                st,
            );
        }
        "downloads" => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.85),
                    Pos2::new(c.x, c.y + r * 0.35),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.52, c.y - r * 0.1),
                    Pos2::new(c.x, c.y + r * 0.4),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.52, c.y - r * 0.1),
                    Pos2::new(c.x, c.y + r * 0.4),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y + r * 0.8),
                    Pos2::new(c.x + r * 0.75, c.y + r * 0.8),
                ],
                st,
            );
        }
        "documents" => {
            let doc = Rect::from_center_size(c, Vec2::new(r * 1.35, r * 1.7));
            painter.rect_stroke(doc, Rounding::same(2.0), st);
            painter.line_segment(
                [
                    Pos2::new(doc.left() + r * 0.28, c.y - r * 0.18),
                    Pos2::new(doc.right() - r * 0.28, c.y - r * 0.18),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(doc.left() + r * 0.28, c.y + r * 0.28),
                    Pos2::new(doc.right() - r * 0.28, c.y + r * 0.28),
                ],
                st,
            );
        }
        "pictures" => {
            let frame = Rect::from_center_size(c, Vec2::new(r * 1.8, r * 1.35));
            painter.rect_stroke(frame, Rounding::same(2.0), st);
            painter.circle_filled(
                Pos2::new(frame.left() + r * 0.5, frame.top() + r * 0.42),
                r * 0.16,
                color,
            );
            let mtn = vec![
                Pos2::new(frame.left() + r * 0.15, frame.bottom() - r * 0.15),
                Pos2::new(frame.left() + r * 0.65, frame.center().y),
                Pos2::new(frame.center().x + r * 0.1, frame.bottom() - r * 0.32),
                Pos2::new(frame.right() - r * 0.45, frame.center().y - r * 0.1),
                Pos2::new(frame.right() - r * 0.15, frame.bottom() - r * 0.15),
            ];
            painter.add(Shape::line(mtn, st));
        }
        "music" => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y + r * 0.55),
                    Pos2::new(c.x - r * 0.3, c.y - r * 0.65),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y - r * 0.65),
                    Pos2::new(c.x + r * 0.65, c.y - r * 0.85),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.65, c.y - r * 0.85),
                    Pos2::new(c.x + r * 0.65, c.y + r * 0.35),
                ],
                st,
            );
            painter.circle_filled(Pos2::new(c.x - r * 0.48, c.y + r * 0.6), r * 0.24, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.47, c.y + r * 0.4), r * 0.24, color);
        }
        "videos" => {
            let box_r = Rect::from_center_size(
                Pos2::new(c.x - r * 0.18, c.y),
                Vec2::new(r * 1.35, r * 1.1),
            );
            painter.rect_stroke(box_r, Rounding::same(2.0), st);
            let tri = vec![
                Pos2::new(box_r.right() + r * 0.05, c.y),
                Pos2::new(c.x + r * 0.9, c.y - r * 0.42),
                Pos2::new(c.x + r * 0.9, c.y + r * 0.42),
            ];
            painter.add(Shape::closed_line(tri, st));
        }
        "recycle" => {
            let bin = Rect::from_min_max(
                Pos2::new(c.x - r * 0.6, c.y - r * 0.45),
                Pos2::new(c.x + r * 0.6, c.y + r * 0.85),
            );
            painter.rect_stroke(bin, Rounding::same(2.0), st);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.85, c.y - r * 0.45),
                    Pos2::new(c.x + r * 0.85, c.y - r * 0.45),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y - r * 0.78),
                    Pos2::new(c.x + r * 0.3, c.y - r * 0.78),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.22, c.y - r * 0.1),
                    Pos2::new(c.x - r * 0.22, c.y + r * 0.55),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.22, c.y - r * 0.1),
                    Pos2::new(c.x + r * 0.22, c.y + r * 0.55),
                ],
                st,
            );
        }
        "drive" => {
            let body = Rect::from_center_size(
                Pos2::new(c.x, c.y + r * 0.15),
                Vec2::new(r * 1.85, r * 0.85),
            );
            painter.rect_stroke(body, Rounding::same(2.5), st);
            painter.line_segment(
                [
                    Pos2::new(body.left(), body.center().y),
                    Pos2::new(body.right(), body.center().y),
                ],
                Stroke::new(1.0_f32, color),
            );
            painter.circle_filled(
                Pos2::new(body.right() - r * 0.35, body.top() + r * 0.22),
                r * 0.13,
                color,
            );
        }
        "folder" => {
            // Authentic macOS layered 3D folder icon (back shell + curved tab + brighter front flap + specular lip)
            let back_col = mix(color, Color32::BLACK, 0.24);
            let front_col = color;
            let lip_col = mix(color, Color32::WHITE, 0.38);
            let rad = (r * 0.28).clamp(2.0, 5.5);

            // Back shell + tab
            let back = Rect::from_min_max(
                Pos2::new(c.x - r * 0.96, c.y - r * 0.56),
                Pos2::new(c.x + r * 0.96, c.y + r * 0.76),
            );
            let tab = Rect::from_min_max(
                Pos2::new(c.x - r * 0.96, c.y - r * 0.80),
                Pos2::new(c.x - r * 0.10, c.y - r * 0.32),
            );
            painter.rect_filled(
                tab,
                Rounding {
                    nw: rad,
                    ne: rad * 1.1,
                    sw: 0.0,
                    se: 0.0,
                },
                back_col,
            );
            painter.rect_filled(back, Rounding::same(rad), back_col);

            // Front flap slightly lower with subtle depth shadow & crisp top highlight
            let front = Rect::from_min_max(
                Pos2::new(c.x - r * 0.96, c.y - r * 0.34),
                Pos2::new(c.x + r * 0.96, c.y + r * 0.78),
            );
            painter.rect_filled(
                front.translate(Vec2::new(0.0, -1.0)),
                Rounding::same(rad),
                Color32::from_rgba_unmultiplied(0, 0, 0, 38),
            );
            painter.rect_filled(front, Rounding::same(rad), front_col);
            // Crisp macOS top lip highlight
            painter.line_segment(
                [
                    Pos2::new(front.left() + rad * 0.8, front.top() + 0.9),
                    Pos2::new(front.right() - rad * 0.8, front.top() + 0.9),
                ],
                Stroke::new((r * 0.09).clamp(0.9, 1.8), lip_col),
            );
        }
        _ => {
            let doc = Rect::from_center_size(c, Vec2::new(r * 1.3, r * 1.65));
            painter.rect_filled(doc, Rounding::same(2.0), color);
        }
    }
}

pub fn paint_icon_texture(painter: &Painter, rect: Rect, tex: TextureId) {
    paint_icon_texture_alpha(painter, rect, tex, 1.0);
}

pub fn paint_icon_texture_alpha(painter: &Painter, rect: Rect, tex: TextureId, alpha: f32) {
    let tint = if alpha >= 0.99 {
        Color32::WHITE
    } else {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_premultiplied(a, a, a, a)
    };
    let mut mesh = Mesh::with_texture(tex);
    mesh.add_rect_with_uv(
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        tint,
    );
    painter.add(Shape::mesh(mesh));
}

/// Paint a sidebar / classic icon, honoring worldwide overrides (`wwIcons` - both `#hex` and custom images!).
pub fn paint_special_icon(
    ctx: &Context,
    assets: &mut AssetsCache,
    painter: &Painter,
    rect: Rect,
    kind: &str,
    settings: &Settings,
    theme: &ResolvedTheme,
) {
    if let Some(ov) = settings.ww_icons.get(kind) {
        if let Some(col) = parse_hex(ov) {
            paint_badge(
                painter,
                rect,
                col,
                &kind[..kind.len().min(3)].to_uppercase(),
            );
            return;
        }
        if let Some(tex) = assets.get_icon_texture(ctx, ov) {
            paint_icon_texture(painter, rect, tex);
            return;
        }
    }
    let col = if kind == "folder" {
        theme.folder_color
    } else {
        theme.icon_primary
    };
    paint_glyph(
        painter,
        rect,
        kind,
        col,
        (rect.width() * 0.09).clamp(1.3, 2.5),
    );
}

/// Paint a Home-tab icon using ANY of the 20 built-in Home Icon Styles (or user custom image/color override!).
#[allow(clippy::too_many_arguments)]
pub fn paint_home_icon(
    ctx: &Context,
    assets: &mut AssetsCache,
    painter: &Painter,
    rect: Rect,
    kind: &str,
    style: &str,
    settings: &Settings,
    theme: &ResolvedTheme,
) {
    if let Some(ov) = settings.ww_icons.get(kind) {
        if let Some(col) = parse_hex(ov) {
            paint_badge(
                painter,
                rect,
                col,
                &kind[..kind.len().min(3)].to_uppercase(),
            );
            return;
        }
        if let Some(tex) = assets.get_icon_texture(ctx, ov) {
            paint_icon_texture(painter, rect, tex);
            return;
        }
    }
    if style == "classic" {
        paint_special_icon(ctx, assets, painter, rect, kind, settings, theme);
        return;
    }

    let base_col = match settings.home_color_mode.as_str() {
        "accent" => theme.accent,
        "custom" => parse_hex(&settings.home_color).unwrap_or_else(|| home_kind_color(kind)),
        _ => home_kind_color(kind),
    };

    let c = rect.center();
    let s = rect.width().min(rect.height());
    let glyph_rect = Rect::from_center_size(c, Vec2::splat(s * 0.56));
    let sw = (s * 0.042).clamp(1.4, 2.6);

    match style {
        "tile" => {
            painter.rect_filled(rect, Rounding::same(s * 0.27), base_col);
            painter.rect_stroke(
                rect.shrink(1.0),
                Rounding::same(s * 0.27),
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
            );
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "squircle" => {
            painter.rect_filled(rect, Rounding::same(s * 0.34), base_col);
            painter.rect_stroke(
                rect.shrink(1.0),
                Rounding::same(s * 0.34),
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
            );
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "flat" => {
            painter.circle_filled(c, s * 0.49, base_col);
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "glass" => {
            painter.circle_filled(
                c,
                s * 0.48,
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            );
            painter.circle_stroke(
                c,
                s * 0.48,
                Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 95)),
            );
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "outline" => {
            painter.rect_stroke(
                rect.shrink(1.5),
                Rounding::same(s * 0.26),
                Stroke::new(2.0_f32, base_col),
            );
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "ring" => {
            painter.circle_stroke(c, s * 0.46, Stroke::new(2.8_f32, base_col));
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "duo" => {
            painter.rect_filled(rect, Rounding::same(s * 0.26), with_alpha(base_col, 0.24));
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "neon" => {
            painter.rect_filled(
                rect.expand(3.0),
                Rounding::same(s * 0.28),
                with_alpha(base_col, 0.16),
            );
            painter.rect_stroke(
                rect.expand(1.5),
                Rounding::same(s * 0.28),
                Stroke::new(2.5_f32, with_alpha(base_col, 0.32)),
            );
            painter.rect_stroke(
                rect.shrink(0.5),
                Rounding::same(s * 0.26),
                Stroke::new(2.0_f32, base_col),
            );
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "sticker" => {
            let shadow = rect.translate(Vec2::new(0.0, 3.0));
            painter.rect_filled(shadow, Rounding::same(s * 0.23), base_col);
            painter.rect_filled(rect, Rounding::same(s * 0.23), Color32::WHITE);
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "mono" => {
            let big_g = Rect::from_center_size(c, Vec2::splat(s * 0.72));
            paint_glyph(painter, big_g, kind, theme.text_main, sw * 0.9);
        }
        "gradient" => {
            painter.rect_filled(
                rect,
                Rounding::same(s * 0.30),
                mix(base_col, theme.accent, 0.5),
            );
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "hex" => {
            let mut pts = Vec::with_capacity(6);
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_3;
                pts.push(Pos2::new(
                    c.x + ang.cos() * s * 0.50,
                    c.y + ang.sin() * s * 0.46,
                ));
            }
            painter.add(Shape::convex_polygon(pts, base_col, Stroke::NONE));
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "pill" => {
            let pill_r = Rect::from_center_size(c, Vec2::new(s * 1.28, s * 0.86));
            painter.rect_filled(pill_r, Rounding::same(s * 0.43), base_col);
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "pastel" => {
            let pastel = mix(base_col, Color32::WHITE, 0.80);
            painter.rect_filled(rect, Rounding::same(s * 0.30), pastel);
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "retro" => {
            // Neo-brutalist pop-art retro tile: crisp offset block shadow + bold outline + inner bevel
            let main_r = rect.translate(Vec2::new(-1.5, -1.5));
            let sh_r = main_r.translate(Vec2::new(4.0, 4.0));
            let sh_col = if theme.is_light {
                Color32::from_rgb(18, 18, 22)
            } else {
                mix(base_col, Color32::BLACK, 0.65)
            };
            painter.rect_filled(sh_r, Rounding::same(6.0), sh_col);
            painter.rect_stroke(
                sh_r,
                Rounding::same(6.0),
                Stroke::new(1.5_f32, Color32::from_rgb(15, 15, 18)),
            );
            painter.rect_filled(main_r, Rounding::same(6.0), base_col);
            // Subtle top-left retro pixel bevel highlight
            painter.line_segment(
                [
                    Pos2::new(main_r.left() + 5.0, main_r.top() + 3.0),
                    Pos2::new(main_r.right() - 5.0, main_r.top() + 3.0),
                ],
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 115)),
            );
            painter.rect_stroke(
                main_r,
                Rounding::same(6.0),
                Stroke::new(2.4_f32, Color32::from_rgb(15, 15, 18)),
            );
            let g_r = Rect::from_center_size(main_r.center(), Vec2::splat(s * 0.56));
            paint_glyph(painter, g_r, kind, Color32::from_rgb(15, 15, 18), sw * 1.1);
        }
        "frost" => {
            painter.rect_filled(
                rect,
                Rounding::same(s * 0.30),
                Color32::from_rgba_unmultiplied(255, 255, 255, 52),
            );
            painter.rect_stroke(
                rect.shrink(0.5),
                Rounding::same(s * 0.30),
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 105)),
            );
            paint_glyph(painter, glyph_rect, kind, base_col, sw);
        }
        "stripe" => {
            painter.rect_filled(rect, Rounding::same(s * 0.26), base_col);
            let stripe_col = Color32::from_rgba_unmultiplied(0, 0, 0, 48);
            for offset in [-0.35f32, -0.05, 0.25] {
                let p1 = Pos2::new(
                    rect.left() + s * (offset + 0.15).max(0.05),
                    rect.top() + s * 0.12,
                );
                let p2 = Pos2::new(
                    rect.left() + s * (offset + 0.55).min(0.95),
                    rect.bottom() - s * 0.12,
                );
                painter.line_segment([p1, p2], Stroke::new(s * 0.11, stripe_col));
            }
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "cut" => {
            let cut = s * 0.24;
            let pts = vec![
                rect.left_top(),
                Pos2::new(rect.right() - cut, rect.top()),
                Pos2::new(rect.right(), rect.top() + cut),
                rect.right_bottom(),
                rect.left_bottom(),
            ];
            painter.add(Shape::convex_polygon(pts, base_col, Stroke::NONE));
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        "badge" => {
            painter.circle_filled(c, s * 0.49, base_col);
            painter.circle_stroke(
                c,
                s * 0.39,
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
            );
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
        _ => {
            painter.rect_filled(rect, Rounding::same(s * 0.26), base_col);
            paint_glyph(painter, glyph_rect, kind, Color32::WHITE, sw);
        }
    }
}

/// Paint a file/folder icon in Details or Grid view (supports `#hex` color AND custom image overrides!).
#[allow(dead_code)]
pub fn paint_file_icon(
    ctx: &Context,
    assets: &mut AssetsCache,
    painter: &Painter,
    rect: Rect,
    entry: &FileEntry,
    settings: &Settings,
    theme: &ResolvedTheme,
) {
    paint_file_icon_alpha(ctx, assets, painter, rect, entry, settings, theme, 1.0);
}

#[allow(clippy::too_many_arguments)]
pub fn paint_file_icon_alpha(
    ctx: &Context,
    assets: &mut AssetsCache,
    painter: &Painter,
    rect: Rect,
    entry: &FileEntry,
    settings: &Settings,
    theme: &ResolvedTheme,
    alpha: f32,
) {
    // 1. Per-path override (color OR image)
    if let Some(ov) = settings.path_icons.get(&entry.path) {
        if let Some(col) = parse_hex(ov) {
            let lbl = if entry.is_dir {
                "DIR".to_string()
            } else if !entry.ext.is_empty() {
                entry.ext.chars().take(4).collect::<String>().to_uppercase()
            } else {
                "FILE".to_string()
            };
            paint_badge(painter, rect, with_alpha(col, alpha), &lbl);
            return;
        }
        if let Some(tex) = assets.get_icon_texture(ctx, ov) {
            paint_icon_texture_alpha(painter, rect, tex, alpha);
            return;
        }
    }

    // 2. Directory icons
    if entry.is_dir {
        let low = entry.name.to_lowercase();
        let kind = match low.as_str() {
            "downloads" => "downloads",
            "documents" => "documents",
            "pictures" => "pictures",
            "music" => "music",
            "videos" => "videos",
            "desktop" => "desktop",
            _ => "folder",
        };
        if alpha < 0.99 {
            let mut dimmed = theme.clone();
            dimmed.folder_color = with_alpha(theme.folder_color, alpha);
            dimmed.icon_primary = with_alpha(theme.icon_primary, alpha);
            dimmed.accent = with_alpha(theme.accent, alpha);
            paint_special_icon(ctx, assets, painter, rect, kind, settings, &dimmed);
        } else {
            paint_special_icon(ctx, assets, painter, rect, kind, settings, theme);
        }
        return;
    }

    // 3. Extension override (color OR image) -> default palette -> deterministic hash badge
    if !entry.ext.is_empty() {
        if let Some(ov) = settings.ext_icons.get(&entry.ext) {
            if let Some(col) = parse_hex(ov) {
                let lbl: String = entry.ext.chars().take(4).collect::<String>().to_uppercase();
                paint_badge(painter, rect, with_alpha(col, alpha), &lbl);
                return;
            }
            if let Some(tex) = assets.get_icon_texture(ctx, ov) {
                paint_icon_texture_alpha(painter, rect, tex, alpha);
                return;
            }
        }
        if settings.use_shell_icons {
            if let Some(tex) = assets.get_shell_icon_texture(ctx, &entry.path, &entry.ext) {
                paint_icon_texture_alpha(painter, rect, tex, alpha);
                return;
            }
        }
        let color = default_ext_color(&entry.ext).unwrap_or_else(|| hash_ext_color(&entry.ext));
        let lbl: String = entry.ext.chars().take(4).collect::<String>().to_uppercase();
        paint_badge(painter, rect, color, &lbl);
        return;
    }
    if settings.use_shell_icons {
        if let Some(tex) = assets.get_shell_icon_texture(ctx, &entry.path, "") {
            paint_icon_texture_alpha(painter, rect, tex, alpha);
            return;
        }
    }

    // 4. Generic extensionless file
    paint_glyph(painter, rect, "file", theme.file_fill, 1.5);
}

pub fn paint_badge(painter: &Painter, rect: Rect, color: Color32, label: &str) {
    let r = (rect.width() * 0.14).clamp(2.5, 6.0);
    painter.rect_filled(rect, Rounding::same(r), color);
    let font_size = (rect.height() * 0.30).clamp(6.5, 12.0);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(font_size),
        Color32::WHITE,
    );
}
