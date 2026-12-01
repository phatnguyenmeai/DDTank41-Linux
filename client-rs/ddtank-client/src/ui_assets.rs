use std::io::Read;

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use flate2::read::ZlibDecoder;
use swf::Tag;

use crate::worker::RgbaBitmap;

/// Applies a warm Gunny/DDTank-inspired visual theme (golden borders, deep navy panels, ivory text).
pub fn apply_gunny_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgba_unmultiplied(20, 29, 48, 242);
    visuals.panel_fill = Color32::from_rgb(18, 25, 40);
    visuals.extreme_bg_color = Color32::from_rgb(12, 18, 30);
    visuals.faint_bg_color = Color32::from_rgb(28, 39, 62);
    visuals.window_stroke = Stroke::new(1.5_f32, Color32::from_rgb(212, 161, 67));
    visuals.window_corner_radius = CornerRadius::same(8);

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(24, 34, 54);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(245, 238, 220));
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(78, 96, 130));
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 62, 96);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(250, 242, 220));
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(168, 130, 58));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(196, 134, 38);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, Color32::from_rgb(255, 222, 128));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = Color32::from_rgb(220, 152, 42);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, Color32::from_rgb(255, 235, 160));
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = Color32::from_rgb(186, 126, 32);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 230, 150));

    ctx.set_visuals(visuals);
}

/// Extracts the Gunny Hall (`1000x600`) background bitmap from `hall.swf`.
pub fn extract_hall_background(swf_bytes: &[u8]) -> Option<RgbaBitmap> {
    let swf_buf = swf::decompress_swf(swf_bytes).ok()?;
    let swf_file = swf::parse_swf(&swf_buf).ok()?;

    let mut best: Option<RgbaBitmap> = None;
    for tag in &swf_file.tags {
        let candidate = match tag {
            Tag::DefineBitsJpeg2 { jpeg_data, .. } => decode_jpeg_rgba(jpeg_data, None),
            Tag::DefineBitsJpeg3(j) => decode_jpeg_rgba(j.data, Some(j.alpha_data)),
            Tag::DefineBitsLossless(l) => decode_lossless_rgba(l),
            _ => None,
        };
        if let Some(bmp) = candidate {
            // The Gunny Hall background in hall.swf is 1000x600 (exact match wins immediately).
            if bmp.width == 1000 && bmp.height == 600 {
                return Some(bmp);
            }
            if bmp.width >= 800 && bmp.height >= 450 {
                let area = bmp.width as u64 * bmp.height as u64;
                let best_area = best
                    .as_ref()
                    .map(|b| b.width as u64 * b.height as u64)
                    .unwrap_or(0);
                if area > best_area {
                    best = Some(bmp);
                }
            }
        }
    }
    best
}

fn decode_jpeg_rgba(jpeg_data: &[u8], alpha_zlib: Option<&[u8]>) -> Option<RgbaBitmap> {
    // Strip legacy SWF erroneous JPEG header bytes (0xFF 0xD9 0xFF 0xD8) if present.
    let cleaned = if jpeg_data.starts_with(&[0xFF, 0xD9, 0xFF, 0xD8]) {
        &jpeg_data[4..]
    } else {
        jpeg_data
    };
    let mut img = image::load_from_memory(cleaned).ok()?.to_rgba8();
    if let Some(alpha_z) = alpha_zlib {
        if !alpha_z.is_empty() {
            let mut dec = ZlibDecoder::new(alpha_z);
            let mut alpha = Vec::new();
            if dec.read_to_end(&mut alpha).is_ok() {
                let raw = img.as_mut();
                for (i, a) in alpha.iter().enumerate() {
                    let idx = i * 4 + 3;
                    if idx < raw.len() {
                        raw[idx] = *a;
                    }
                }
            }
        }
    }
    let (width, height) = img.dimensions();
    Some(RgbaBitmap {
        width,
        height,
        pixels: img.into_raw(),
    })
}

fn decode_lossless_rgba(l: &swf::DefineBitsLossless<'_>) -> Option<RgbaBitmap> {
    let mut dec = ZlibDecoder::new(l.data.as_ref());
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw).ok()?;
    let w = l.width as usize;
    let h = l.height as usize;
    let mut out = vec![0u8; w * h * 4];

    match l.format {
        swf::BitmapFormat::Rgb32 => {
            if raw.len() < w * h * 4 {
                return None;
            }
            for i in 0..(w * h) {
                let a = if l.version == 2 { raw[i * 4] } else { 255 };
                let r = raw[i * 4 + 1];
                let g = raw[i * 4 + 2];
                let b = raw[i * 4 + 3];
                if l.version == 2 && a > 0 && a < 255 {
                    out[i * 4] = ((r as u16 * 255) / a as u16).min(255) as u8;
                    out[i * 4 + 1] = ((g as u16 * 255) / a as u16).min(255) as u8;
                    out[i * 4 + 2] = ((b as u16 * 255) / a as u16).min(255) as u8;
                } else {
                    out[i * 4] = r;
                    out[i * 4 + 1] = g;
                    out[i * 4 + 2] = b;
                }
                out[i * 4 + 3] = a;
            }
            Some(RgbaBitmap {
                width: l.width as u32,
                height: l.height as u32,
                pixels: out,
            })
        }
        _ => None,
    }
}

/// Extracts the primary idle sprite bitmap (`>= 32x32`) from a DDTank living/NPC `.swf`.
pub fn extract_npc_sprite(swf_bytes: &[u8]) -> Option<RgbaBitmap> {
    let swf_buf = swf::decompress_swf(swf_bytes).ok()?;
    let swf_file = swf::parse_swf(&swf_buf).ok()?;

    for tag in &swf_file.tags {
        let candidate = match tag {
            Tag::DefineBitsJpeg2 { jpeg_data, .. } => decode_jpeg_rgba(jpeg_data, None),
            Tag::DefineBitsJpeg3(j) => decode_jpeg_rgba(j.data, Some(j.alpha_data)),
            Tag::DefineBitsLossless(l) => decode_lossless_rgba(l),
            _ => None,
        };
        if let Some(bmp) = candidate {
            if bmp.width >= 32 && bmp.height >= 32 {
                return Some(bmp);
            }
        }
    }
    None
}

