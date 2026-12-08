use crate::themes::{mix, with_alpha, ResolvedTheme};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke, TextureId, Vec2};

/// Harmonious concentric corner radii for the active theme:
/// `(panel_r, card_r, input_r, item_r)`
pub fn concentric_radii(theme: &ResolvedTheme) -> (f32, f32, f32, f32) {
    if theme.is_macos || theme.is_liquid {
        let p = theme.radius.clamp(14.0, 20.0);
        (p, 12.0, 16.0, 10.0)
    } else {
        let p = theme.radius.clamp(0.0, 24.0).min(10.0);
        let c = (p - 1.0).clamp(4.0, 9.0);
        let inp = (p - 2.0).clamp(4.0, 8.0);
        let it = (p - 3.0).clamp(4.0, 7.0);
        (p, c, inp, it)
    }
}

/// Paint the full-window background (custom wallpaper or crisp theme canvas).
pub fn paint_window_background(
    painter: &Painter,
    rect: Rect,
    theme: &ResolvedTheme,
    sharp_tex: Option<TextureId>,
) {
    if theme.perf_mode && !theme.is_glass && sharp_tex.is_none() {
        painter.rect_filled(rect, Rounding::ZERO, mix(theme.g1, theme.g2, 0.45));
        return;
    }

    if let Some(tex) = sharp_tex {
        let mut mesh = Mesh::with_texture(tex);
        mesh.add_rect_with_uv(
            rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.add(Shape::mesh(mesh));
    } else {
        painter.rect_filled(rect, Rounding::ZERO, mix(theme.g1, theme.g2, 0.5));
    }

    if theme.is_hacker && !theme.perf_mode {
        let line_col = Color32::from_rgba_unmultiplied(57, 255, 20, 12);
        let mut y = rect.top();
        while y < rect.bottom() {
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(1.0_f32, line_col),
            );
            y += 4.0;
        }
    }

    if theme.is_neon && !theme.perf_mode {
        paint_neon_glow_rect(
            painter,
            rect.shrink(1.0),
            Rounding::ZERO,
            theme.accent,
            theme.neon_glow,
            true,
        );
    }
}

/// Build a high-resolution rounded-rectangle polygon (20 segments per corner) for silky-smooth curves.
fn rounded_rect_points(rect: Rect, rounding: Rounding) -> Vec<Pos2> {
    let max_r = (rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let r_nw = rounding.nw.min(max_r);
    let r_ne = rounding.ne.min(max_r);
    let r_se = rounding.se.min(max_r);
    let r_sw = rounding.sw.min(max_r);

    let segs = 6usize;
    let mut pts = Vec::with_capacity((segs + 1) * 4);
    let corners = [
        (
            Pos2::new(rect.right() - r_ne, rect.top() + r_ne),
            r_ne,
            -std::f32::consts::FRAC_PI_2,
            0.0,
        ),
        (
            Pos2::new(rect.right() - r_se, rect.bottom() - r_se),
            r_se,
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r_sw, rect.bottom() - r_sw),
            r_sw,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + r_nw, rect.top() + r_nw),
            r_nw,
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];

    for (center, r, a0, a1) in corners {
        if r <= 0.5 {
            pts.push(center);
        } else {
            for i in 0..=segs {
                let t = i as f32 / segs as f32;
                let ang = a0 + (a1 - a0) * t;
                pts.push(Pos2::new(
                    center.x + ang.cos() * r,
                    center.y + ang.sin() * r,
                ));
            }
        }
    }
    pts
}

/// Draw a silky-smooth rounded-rectangle textured mesh sampling `tex` at screen UV coordinates.
/// Inset by 1.0px so un-feathered mesh triangles never poke past the anti-aliased outer border!
pub fn paint_rounded_backdrop_blur(
    painter: &Painter,
    rect: Rect,
    rounding: Rounding,
    screen_rect: Rect,
    tex: TextureId,
    tint: Color32,
) {
    let inset_rect = rect.shrink(1.0);
    if inset_rect.width() <= 2.0 || inset_rect.height() <= 2.0 {
        return;
    }
    let inset_r = Rounding {
        nw: (rounding.nw - 1.0).max(0.0),
        ne: (rounding.ne - 1.0).max(0.0),
        sw: (rounding.sw - 1.0).max(0.0),
        se: (rounding.se - 1.0).max(0.0),
    };
    let pts = rounded_rect_points(inset_rect, inset_r);
    if pts.len() < 3 {
        return;
    }
    let sw = screen_rect.width().max(1.0);
    let sh = screen_rect.height().max(1.0);
    let uv_of = |p: Pos2| -> Pos2 {
        Pos2::new(
            ((p.x - screen_rect.left()) / sw).clamp(0.0, 1.0),
            ((p.y - screen_rect.top()) / sh).clamp(0.0, 1.0),
        )
    };

    let mut mesh = Mesh::with_texture(tex);
    let c = inset_rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: c,
        uv: uv_of(c),
        color: tint,
    });
    for &p in &pts {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p,
            uv: uv_of(p),
            color: tint,
        });
    }
    let n = pts.len() as u32;
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + next);
    }
    painter.add(Shape::mesh(mesh));
}

/// Silky Apple-style ambient floating drop shadow beneath floating sidebar & capsules.
pub fn paint_liquid_shadow(painter: &Painter, rect: Rect, rounding: Rounding, is_light: bool) {
    let layers: [(f32, f32, u8); 2] = if is_light {
        [(6.0, 3.0, 6), (2.0, 1.2, 12)]
    } else {
        [(6.0, 3.0, 20), (2.0, 1.2, 34)]
    };
    for (exp, dy, alpha) in layers {
        let srect = rect.expand(exp).translate(Vec2::new(0.0, dy));
        let sr = Rounding {
            nw: rounding.nw + exp * 0.65,
            ne: rounding.ne + exp * 0.65,
            sw: rounding.sw + exp * 0.65,
            se: rounding.se + exp * 0.65,
        };
        painter.rect_filled(srect, sr, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
    }
}

/// Multi-ring feathered neon bloom around any rounded rectangle.
pub fn paint_neon_glow_rect(
    painter: &Painter,
    rect: Rect,
    rounding: Rounding,
    color: Color32,
    strength: f32,
    inner_glow: bool,
) {
    let s = strength.clamp(0.20, 1.0);
    let rings: [(f32, f32, f32); 6] = [
        (10.0, 4.5, 0.07 * s),
        (7.2, 3.6, 0.13 * s),
        (4.8, 2.8, 0.22 * s),
        (2.8, 2.2, 0.34 * s),
        (1.2, 1.8, 0.54 * s),
        (0.0, 1.6, 0.90 * s),
    ];
    for (expand, width, alpha) in rings {
        let rr = Rounding {
            nw: if rounding.nw > 0.0 {
                rounding.nw + expand * 0.45
            } else {
                0.0
            },
            ne: if rounding.ne > 0.0 {
                rounding.ne + expand * 0.45
            } else {
                0.0
            },
            sw: if rounding.sw > 0.0 {
                rounding.sw + expand * 0.45
            } else {
                0.0
            },
            se: if rounding.se > 0.0 {
                rounding.se + expand * 0.45
            } else {
                0.0
            },
        };
        painter.rect_stroke(
            rect.expand(expand),
            rr,
            Stroke::new(width, with_alpha(color, alpha)),
        );
    }
    if inner_glow {
        painter.rect_stroke(
            rect.shrink(1.5),
            rounding,
            Stroke::new(2.4_f32, with_alpha(color, 0.32 * s)),
        );
        painter.rect_stroke(
            rect.shrink(3.5),
            rounding,
            Stroke::new(3.0_f32, with_alpha(color, 0.12 * s)),
        );
    }
}

/// Paint a crisp, silky-smooth floating macOS Liquid Glass capsule pill (matches Apple macOS 26 Finder).
#[allow(clippy::too_many_arguments)]
pub fn paint_liquid_capsule(
    painter: &Painter,
    rect: Rect,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
    hover_t: f32,
    press_t: f32,
) {
    let scale_delta = hover_t * 0.5 - press_t * 0.65;
    let draw_rect = rect.expand(scale_delta);
    let pill_r = Rounding::same(draw_rect.height() * 0.5);

    if !theme.perf_mode {
        // Silky multi-layer floating capsule shadow (anti-aliased)
        let sh_layers: [(f32, f32, u8); 2] = if theme.is_light {
            [(3.5, 2.0, 8), (1.0, 0.8, 12)]
        } else {
            [(3.5, 2.0, 20), (1.0, 0.8, 32)]
        };
        for (exp, dy, a) in sh_layers {
            let sr = draw_rect.expand(exp).translate(Vec2::new(0.0, dy));
            painter.rect_filled(
                sr,
                Rounding::same(sr.height() * 0.5),
                Color32::from_rgba_unmultiplied(0, 0, 0, a),
            );
        }
        if theme.blur_opacity > 0.01 {
            if let Some(tex) = blurred_tex {
                paint_rounded_backdrop_blur(
                    painter,
                    draw_rect,
                    pill_r,
                    screen_rect,
                    tex,
                    with_alpha(Color32::WHITE, theme.blur_opacity * 0.65),
                );
            }
        }
    }

    let glass_fill = if theme.is_light {
        let a = (232.0 + hover_t * 18.0 - press_t * 10.0).clamp(210.0, 250.0) as u8;
        Color32::from_rgba_unmultiplied(255, 255, 255, a)
    } else {
        let a = (195.0 + hover_t * 25.0 + press_t * 12.0).clamp(175.0, 235.0) as u8;
        Color32::from_rgba_unmultiplied(44, 46, 52, a)
    };
    painter.rect_filled(draw_rect, pill_r, glass_fill);

    // Clean static specular hairline border (zero moving top line!)
    let border_col = if theme.is_light {
        Color32::from_rgba_unmultiplied(0, 0, 0, (18.0 + hover_t * 12.0) as u8)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, (36.0 + hover_t * 22.0) as u8)
    };
    painter.rect_stroke(draw_rect, pill_r, Stroke::new(1.0_f32, border_col));
}

/// Paint a clean, silky-smooth floating glass / Fluent panel (zero pixelated corners, zero moving lines!).
pub fn paint_floating_panel(
    painter: &Painter,
    rect: Rect,
    fill: Color32,
    rounding: Rounding,
    theme: &ResolvedTheme,
    screen_rect: Rect,
    blurred_tex: Option<TextureId>,
) {
    // 0. Silky ambient floating shadow for macOS Liquid Glass panels
    if (theme.is_liquid || theme.is_macos) && !theme.perf_mode {
        paint_liquid_shadow(painter, rect, rounding, theme.is_light);
    }

    // 1. Frosted-glass backdrop blur (inset by 1px & 20-seg corners so edges are 100% smooth!)
    let want_blur = (theme.is_glass || theme.is_liquid || theme.is_macos)
        && !theme.perf_mode
        && theme.blur_opacity > 0.01;
    if want_blur {
        if let Some(tex) = blurred_tex {
            let blur_tint = with_alpha(Color32::WHITE, theme.blur_opacity);
            paint_rounded_backdrop_blur(painter, rect, rounding, screen_rect, tex, blur_tint);
        }
    }

    // 2. Smooth anti-aliased panel fill
    painter.rect_filled(rect, rounding, fill);

    // 3. Multi-ring Neon glow bloom
    if theme.is_neon && !theme.perf_mode {
        paint_neon_glow_rect(painter, rect, rounding, theme.accent, theme.neon_glow, true);
    }

    // 4. Crisp anti-aliased hairline border (clean & static — no moving top line!)
    let border_w = if theme.is_neon { 1.6_f32 } else { 1.0_f32 };
    let border_col = if theme.is_neon {
        with_alpha(theme.accent, (0.55 + theme.neon_glow * 0.45).min(1.0))
    } else if theme.is_liquid || theme.is_macos {
        if theme.is_light {
            Color32::from_rgba_unmultiplied(0, 0, 0, 18)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 34)
        }
    } else {
        theme.border
    };
    painter.rect_stroke(rect, rounding, Stroke::new(border_w, border_col));
}
