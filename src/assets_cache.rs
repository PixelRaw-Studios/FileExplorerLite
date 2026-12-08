use crate::themes::{mix, ResolvedTheme};
use base64::Engine as _;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

/// Caches the pre-rendered sharp background texture, the pre-blurred frosted-glass
/// backdrop texture (3-pass separable box blur + saturation boost, ~256 KB RAM),
/// and any user-configured custom icon textures (from `data:` URLs or local paths).
#[derive(Default)]
pub struct AssetsCache {
    bg_key: String,
    pub bg_sharp: Option<TextureHandle>,
    pub bg_blurred: Option<TextureHandle>,
    pub adaptive_tint: Option<Color32>,

    wall_key: String,
    wall_rgba: Option<(usize, usize, Vec<u8>)>,

    icons: HashMap<String, Option<TextureHandle>>,
    shell_icons: HashMap<String, Option<TextureHandle>>,
}

impl AssetsCache {
    /// Release all cached backdrop & icon textures immediately when hiding to background
    /// so background RAM usage drops to the absolute minimum.
    #[allow(dead_code)]
    pub fn clear_gpu_caches(&mut self) {
        self.bg_key.clear();
        self.bg_sharp = None;
        self.bg_blurred = None;
        self.wall_rgba = None;
        self.wall_key.clear();
        self.icons.clear();
        self.shell_icons.clear();
    }

    /// Ensure both the sharp background and the frosted-glass blurred backdrop textures
    /// match the current theme + wallpaper. Only recomputes when theme or wallpaper changes!
    pub fn ensure_background(&mut self, ctx: &Context, theme: &ResolvedTheme, wallpaper: &str) {
        // 1. Decode wallpaper if changed
        if self.wall_key != wallpaper {
            self.wall_key = wallpaper.to_string();
            self.wall_rgba = if wallpaper.trim().is_empty() {
                None
            } else {
                decode_image_to_rgba(wallpaper, 480)
            };
            self.bg_key.clear(); // force backdrop rebuild
        }

        let key = format!(
            "{:?}|{:?}|{:.0}|{:?}|{:?}|{}|{}|{}",
            theme.g1,
            theme.g2,
            theme.grad_angle,
            theme.glow1,
            theme.glow2,
            theme.is_liquid,
            theme.is_macos,
            self.wall_key.len()
        );
        if self.bg_key == key && self.bg_sharp.is_some() && self.bg_blurred.is_some() {
            return;
        }
        self.bg_key = key;

        // 2. Render crisp background (if wallpaper is present, use its resolution up to 640px;
        //    otherwise 320x200 is smooth with bilinear GPU filtering and uses only 256 KB RAM!)
        let (sw, sh, mut sharp_rgba) = if let Some((ww, wh, ref wdata)) = self.wall_rgba {
            (ww, wh, wdata.clone())
        } else {
            let w = 240usize;
            let h = 150usize;
            (w, h, render_theme_art_rgba(w, h, theme))
        };

        let sharp_img = ColorImage::from_rgba_unmultiplied([sw, sh], &sharp_rgba);
        self.bg_sharp = Some(ctx.load_texture("fx_bg_sharp", sharp_img, TextureOptions::LINEAR));

        // 3. Build 240x150 frosted-glass blurred backdrop (fast 3-pass separable box blur + saturate)
        let bw = 160usize;
        let bh = 100usize;
        let mut blur_buf = if sw == bw && sh == bh {
            sharp_rgba.clone()
        } else {
            downsample_rgba(&sharp_rgba, sw, sh, bw, bh)
        };
        let _ = &mut sharp_rgba;

        // Radius 8 on 240x150 = ~38px visual blur on a 1160px window!
        let radius = if theme.is_liquid {
            9
        } else if theme.is_macos {
            8
        } else {
            7
        };
        box_blur_3pass(&mut blur_buf, bw, bh, radius);
        let sat = if theme.is_liquid {
            1.55
        } else if theme.is_macos {
            1.45
        } else {
            1.25
        };
        boost_saturation(&mut blur_buf, sat);

        // Compute average ambient RGB tint for Liquid Glass adaptive tinting
        let mut sr: u64 = 0;
        let mut sg: u64 = 0;
        let mut sb: u64 = 0;
        let px_count = (bw * bh).max(1) as u64;
        for chunk in blur_buf.as_chunks::<4>().0 {
            sr += chunk[0] as u64;
            sg += chunk[1] as u64;
            sb += chunk[2] as u64;
        }
        self.adaptive_tint = Some(Color32::from_rgb(
            (sr / px_count) as u8,
            (sg / px_count) as u8,
            (sb / px_count) as u8,
        ));
        let blur_img = ColorImage::from_rgba_unmultiplied([bw, bh], &blur_buf);
        self.bg_blurred = Some(ctx.load_texture("fx_bg_blurred", blur_img, TextureOptions::LINEAR));
    }

    /// Extract & cache the real native Windows Explorer shell icon for a file/extension.
    pub fn get_shell_icon_texture(
        &mut self,
        ctx: &Context,
        path: &str,
        ext: &str,
    ) -> Option<egui::TextureId> {
        let ext_low = ext.to_ascii_lowercase();
        let per_file = matches!(
            ext_low.as_str(),
            "exe" | "lnk" | "ico" | "scr" | "cur" | "url"
        );
        let cache_key = if per_file {
            format!("p:{}", path.to_ascii_lowercase())
        } else {
            format!("e:{}", ext_low)
        };
        if !self.shell_icons.contains_key(&cache_key) {
            if self.shell_icons.len() >= 192 {
                return None; // Avoid thrashing/re-extracting icons mid-frame in huge folders!
            }
            let handle =
                crate::fs_ops::extract_shell_icon_rgba(path, &ext_low).map(|(w, h, rgba)| {
                    let img = ColorImage::from_rgba_premultiplied([w, h], &rgba);
                    ctx.load_texture(
                        format!("fx_sh_{}", self.shell_icons.len()),
                        img,
                        TextureOptions::LINEAR,
                    )
                });
            self.shell_icons.insert(cache_key.clone(), handle);
        }
        self.shell_icons
            .get(&cache_key)
            .and_then(|o| o.as_ref())
            .map(|h| h.id())
    }

    /// Decode & cache a custom icon image (`data:image/...;base64,...` or local file path).
    pub fn get_icon_texture(&mut self, ctx: &Context, spec: &str) -> Option<egui::TextureId> {
        let s = spec.trim();
        if s.is_empty() || s.starts_with('#') {
            return None;
        }
        if !self.icons.contains_key(s) {
            let handle = decode_image_to_rgba(s, 64).map(|(w, h, rgba)| {
                let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                ctx.load_texture(
                    format!("fx_ico_{}", self.icons.len()),
                    img,
                    TextureOptions::LINEAR,
                )
            });
            self.icons.insert(s.to_string(), handle);
            // Bound cache to 128 icons for 2GB RAM safety
            if self.icons.len() > 128 {
                self.icons.clear();
            }
        }
        self.icons.get(s).and_then(|o| o.as_ref()).map(|h| h.id())
    }
}

/// Load a user-selected image file, resize to `max_side`, and encode as a compact `data:` URL
/// so it persists in `settings.json` and travels with Export/Import Profile!
pub fn encode_image_to_data_url(
    path: &Path,
    max_side: u32,
    as_jpeg: bool,
) -> Result<String, String> {
    let img = image::open(path).map_err(|e| format!("Could not read image: {}", e))?;
    let resized = if img.width() > max_side || img.height() > max_side {
        img.resize(max_side, max_side, FilterType::Triangle)
    } else {
        img
    };
    let mut out = Cursor::new(Vec::new());
    if as_jpeg {
        let rgb = resized.to_rgb8();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78);
        enc.encode_image(&rgb).map_err(|e| e.to_string())?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(out.into_inner());
        Ok(format!("data:image/jpeg;base64,{}", b64))
    } else {
        resized
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(out.into_inner());
        Ok(format!("data:image/png;base64,{}", b64))
    }
}

fn decode_image_to_rgba(spec: &str, max_side: u32) -> Option<(usize, usize, Vec<u8>)> {
    let dyn_img = if let Some(rest) = spec.strip_prefix("data:") {
        let (_, b64_part) = rest.split_once(";base64,")?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64_part.trim())
            .ok()?;
        image::load_from_memory(&bytes).ok()?
    } else {
        let p = Path::new(spec);
        if !p.exists() {
            return None;
        }
        image::open(p).ok()?
    };

    let resized = if dyn_img.width() > max_side || dyn_img.height() > max_side {
        dyn_img.resize(max_side, max_side, FilterType::Triangle)
    } else {
        dyn_img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w as usize, h as usize, rgba.into_raw()))
}

fn render_theme_art_rgba(w: usize, h: usize, theme: &ResolvedTheme) -> Vec<u8> {
    let mut buf = vec![0u8; w * h * 4];
    let rad = (theme.grad_angle - 90.0).to_radians();
    let dx = rad.cos();
    let dy = rad.sin();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let half_diag = cx.hypot(cy).max(1.0);

    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let proj = ((x as f32 - cx) * dx + (y as f32 - cy) * dy) / half_diag;
            let t = (proj * 0.5 + 0.5).clamp(0.0, 1.0);
            let base = mix(theme.g1, theme.g2, t);
            let mut r = base.r() as f32;
            let mut g = base.g() as f32;
            let mut b = base.b() as f32;

            for glow in [theme.glow1, theme.glow2].into_iter().flatten() {
                let (gc, gx, gy, ga) = glow;
                let dist = ((fx - gx).powi(2) + (fy - gy).powi(2)).sqrt();
                let falloff = (1.0 - dist / 0.68).clamp(0.0, 1.0);
                let a = falloff * falloff * ga;
                r = r * (1.0 - a) + gc.r() as f32 * a;
                g = g * (1.0 - a) + gc.g() as f32 * a;
                b = b * (1.0 - a) + gc.b() as f32 * a;
            }

            let idx = (y * w + x) * 4;
            buf[idx] = r.clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.clamp(0.0, 255.0) as u8;
            buf[idx + 2] = b.clamp(0.0, 255.0) as u8;
            buf[idx + 3] = 255;
        }
    }
    buf
}

fn downsample_rgba(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut dst = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let sy = (y * sh) / dh;
        for x in 0..dw {
            let sx = (x * sw) / dw;
            let si = (sy * sw + sx) * 4;
            let di = (y * dw + x) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    dst
}

/// Fast 3-pass separable box blur (visually indistinguishable from Gaussian blur, O(W*H) time).
fn box_blur_3pass(buf: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w < 2 || h < 2 {
        return;
    }
    let mut tmp = vec![0u8; buf.len()];
    for _ in 0..3 {
        // Horizontal pass: buf -> tmp
        let win = (radius * 2 + 1) as u32;
        for y in 0..h {
            let row = y * w;
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            for dx in -(radius as isize)..=(radius as isize) {
                let sx = dx.clamp(0, (w - 1) as isize) as usize;
                let i = (row + sx) * 4;
                sr += buf[i] as u32;
                sg += buf[i + 1] as u32;
                sb += buf[i + 2] as u32;
            }
            for x in 0..w {
                let di = (row + x) * 4;
                tmp[di] = (sr / win) as u8;
                tmp[di + 1] = (sg / win) as u8;
                tmp[di + 2] = (sb / win) as u8;
                tmp[di + 3] = 255;

                let old_x = (x as isize - radius as isize).clamp(0, (w - 1) as isize) as usize;
                let new_x = (x as isize + radius as isize + 1).clamp(0, (w - 1) as isize) as usize;
                let oi = (row + old_x) * 4;
                let ni = (row + new_x) * 4;
                sr = sr + buf[ni] as u32 - buf[oi] as u32;
                sg = sg + buf[ni + 1] as u32 - buf[oi + 1] as u32;
                sb = sb + buf[ni + 2] as u32 - buf[oi + 2] as u32;
            }
        }
        // Vertical pass: tmp -> buf
        for x in 0..w {
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            for dy in -(radius as isize)..=(radius as isize) {
                let sy = dy.clamp(0, (h - 1) as isize) as usize;
                let i = (sy * w + x) * 4;
                sr += tmp[i] as u32;
                sg += tmp[i + 1] as u32;
                sb += tmp[i + 2] as u32;
            }
            for y in 0..h {
                let di = (y * w + x) * 4;
                buf[di] = (sr / win) as u8;
                buf[di + 1] = (sg / win) as u8;
                buf[di + 2] = (sb / win) as u8;
                buf[di + 3] = 255;

                let old_y = (y as isize - radius as isize).clamp(0, (h - 1) as isize) as usize;
                let new_y = (y as isize + radius as isize + 1).clamp(0, (h - 1) as isize) as usize;
                let oi = (old_y * w + x) * 4;
                let ni = (new_y * w + x) * 4;
                sr = sr + tmp[ni] as u32 - tmp[oi] as u32;
                sg = sg + tmp[ni + 1] as u32 - tmp[oi + 1] as u32;
                sb = sb + tmp[ni + 2] as u32 - tmp[oi + 2] as u32;
            }
        }
    }
}

fn boost_saturation(buf: &mut [u8], factor: f32) {
    for px in buf.as_chunks_mut::<4>().0 {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        px[0] = (luma + (r - luma) * factor).clamp(0.0, 255.0) as u8;
        px[1] = (luma + (g - luma) * factor).clamp(0.0, 255.0) as u8;
        px[2] = (luma + (b - luma) * factor).clamp(0.0, 255.0) as u8;
    }
}
