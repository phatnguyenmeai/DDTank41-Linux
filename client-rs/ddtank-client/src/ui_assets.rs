use std::collections::{HashMap, HashSet};
use std::io::Read;

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Vec2};
use flate2::read::ZlibDecoder;
use swf::Tag;

use crate::worker::{NetCommand, NetWorker, RgbaBitmap};

/// Symbols extracted from each Gunny UI SWF (verified against `Source Flash/FlashSV1/ui/vietnam/swf/`).
pub const TOOLBAR_SYMBOLS: &[&str] = &[
    "asset.toolbar.tasklBtnAsset2",
    "asset.toolbar.emailBtnAsset2",
    "asset.toolbar.ShortCutBtn",
    "asset.toolbar.dailyBtnAsset",
];

pub const ROOMLIST_SYMBOLS: &[&str] = &[
    "asset.DungeonList.DungeonListBG",
    "asset.roomList.bg_01",
    "asset.roomList.lock",
    "asset.roomList.athletics",
    "asset.DungeonList.dungeon",
];

pub const ROOM_SYMBOLS: &[&str] = &[
    "asset.room.view.roomPlayerItemBlueBGAsset",
    "asset.room.view.roomPlayerItemRedBGAsset",
    "asset.room.view.roomPlayerItemYellowBGAsset",
    "asset.room.view.roomPlayerItemWaitBGAsset",
    "asset.room.view.roomPlayerItemHostAsset",
    "asset.room.view.roomPlayerItemReadyIconAsset",
    "asset.room.view.bigMapInfoPanel.mathRoomBigMapInfoPanelBgAsset",
    "asset.room.selectDungeonAsset",
    "asset.room.view.smallMapInfoPanel.roomSmallMapPanelBgAsset",
    "asset.roomLoading.Bg",
];

pub const GAME_HUD_SYMBOLS: &[&str] = &[
    "asset.game.angle.dail",
    "asset.game.angle.halfround",
    "asset.game.handAsset",
    "asset.game.arrowCenterAsset",
    "asset.game.rulingAsset",
    "asset.game.rulingGrayStripAsset",
    "asset.game.rulingLightStripAsset",
    "asset.game.rulingBtnAsset",
    "asset.game.dander.bg",
    "asset.game.energy.back",
    "asset.game.prop.RightBack1",
    "asset.game.prop.ItemBack",
    "asset.game.vaneTitleAsset",
    "asset.game.gameCountDown.bg",
    "asset.game.missionInfoBG2Asset",
    "asset.game.tombAsset",
];

pub const GAMEOVER_SYMBOLS: &[&str] = &[
    "asset.experience.characterLightBg",
    "asset.experience.rightViewWin",
    "asset.experience.fightExpItemBg",
    "asset.experience.rightViewTotalBg",
];

pub const BAG_SYMBOLS: &[&str] = &[
    "bagAndInfo.info.personalInfoBgAsset",
    "bagAndInfo.bag.bagMoneyInfo",
];

pub const SHOP_SYMBOLS: &[&str] = &[
    "asset.shop.BodyInfoBg",
    "asset.shop.RightViewBg",
    "asset.shop.LeftMoneyPanel",
    "asset.shop.BgTitle",
];

pub const STORE_SYMBOLS: &[&str] = &[
    "asset.store.StoreBG",
    "asset.store.strengthBG",
];

pub const EMAIL_SYMBOLS: &[&str] = &[
    "asset.email.DiamondBg",
    "asset.email.personBG",
];

pub const QUEST_SYMBOLS: &[&str] = &[
    "asset.core.quest.styleGuideleaf",
    "asset.core.quest.leftBGStyle1",
    "asset.core.quest.titleBG",
];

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

/// GPU texture atlas of named SWF symbols (`SymbolClass` -> `TextureHandle`).
#[derive(Default)]
pub struct UiAtlasCache {
    textures: HashMap<String, TextureHandle>,
    pending: HashMap<String, RgbaBitmap>,
}

impl UiAtlasCache {
    pub fn insert_batch(&mut self, items: HashMap<String, RgbaBitmap>) {
        self.pending.extend(items);
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (sym, bmp) in self.pending.drain() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            let tex = ctx.load_texture(format!("ui_{sym}"), ci, TextureOptions::LINEAR);
            self.textures.insert(sym, tex);
        }
    }

    pub fn get(&self, symbol: &str) -> Option<&TextureHandle> {
        self.textures.get(symbol)
    }

    /// Draws a 9-slice scaled bitmap from a texture so Gunny window borders stay crisp at any size.
    #[allow(dead_code)]
    pub fn draw_nine_slice(
        painter: &egui::Painter,
        tex: &TextureHandle,
        rect: Rect,
        bl: f32,
        bt: f32,
        br: f32,
        bb: f32,
        tint: Color32,
    ) {
        let sz = tex.size_vec2();
        if sz.x <= 1.0 || sz.y <= 1.0 {
            return;
        }
        let u1 = (bl / sz.x).clamp(0.0, 0.45);
        let u2 = (1.0 - br / sz.x).clamp(0.55, 1.0);
        let v1 = (bt / sz.y).clamp(0.0, 0.45);
        let v2 = (1.0 - bb / sz.y).clamp(0.55, 1.0);

        let dl = bl.min(rect.width() * 0.4);
        let dr = br.min(rect.width() * 0.4);
        let dt = bt.min(rect.height() * 0.4);
        let db = bb.min(rect.height() * 0.4);

        let xs = [rect.left(), rect.left() + dl, rect.right() - dr, rect.right()];
        let ys = [rect.top(), rect.top() + dt, rect.bottom() - db, rect.bottom()];
        let us = [0.0, u1, u2, 1.0];
        let vs = [0.0, v1, v2, 1.0];

        for row in 0..3 {
            for col in 0..3 {
                let dst = Rect::from_min_max(
                    Pos2::new(xs[col], ys[row]),
                    Pos2::new(xs[col + 1], ys[row + 1]),
                );
                let uv = Rect::from_min_max(
                    Pos2::new(us[col], vs[row]),
                    Pos2::new(us[col + 1], vs[row + 1]),
                );
                if dst.width() > 0.5 && dst.height() > 0.5 {
                    painter.image(tex.id(), dst, uv, tint);
                }
            }
        }
    }
}

/// GPU cache for multi-frame SWF animations (explosions, projectiles, POW skills, NPCs).
#[derive(Default)]
pub struct AnimCache {
    anims: HashMap<String, Vec<TextureHandle>>,
    pending: HashMap<String, Vec<RgbaBitmap>>,
    requested: HashSet<String>,
}

impl AnimCache {
    pub fn insert_frames(&mut self, key: String, frames: Vec<RgbaBitmap>) {
        if !frames.is_empty() {
            self.pending.insert(key, frames);
        }
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (key, bitmaps) in self.pending.drain() {
            let mut handles = Vec::with_capacity(bitmaps.len());
            for (i, bmp) in bitmaps.into_iter().enumerate() {
                let ci = ColorImage::from_rgba_unmultiplied(
                    [bmp.width as usize, bmp.height as usize],
                    &bmp.pixels,
                );
                handles.push(ctx.load_texture(
                    format!("anim_{key}_{i}"),
                    ci,
                    TextureOptions::LINEAR,
                ));
            }
            self.anims.insert(key, handles);
        }
    }

    pub fn request_once(
        &mut self,
        key: &str,
        rel_path: String,
        cache_path: String,
        slice_sheet: bool,
        worker: &NetWorker,
    ) {
        if self.anims.contains_key(key) {
            return;
        }
        if self.requested.insert(key.to_string()) {
            worker.send(NetCommand::LoadCombatAnim {
                key: key.to_string(),
                rel_path,
                cache_path,
                slice_sheet,
            });
        }
    }

    pub fn get_frame(
        &self,
        key: &str,
        elapsed_s: f32,
        fps: f32,
        looping: bool,
    ) -> Option<&TextureHandle> {
        let frames = self.anims.get(key)?;
        if frames.is_empty() {
            return None;
        }
        let raw_idx = (elapsed_s.max(0.0) * fps) as usize;
        let idx = if looping {
            raw_idx % frames.len()
        } else {
            raw_idx.min(frames.len() - 1)
        };
        frames.get(idx)
    }
}

/// CPU bitmap pair for real jagged crater carving (`crater.png` mask + `craterbrink.png` rim).
pub struct CraterAsset {
    pub crater: RgbaBitmap,
    pub brink: Option<RgbaBitmap>,
}

#[derive(Default)]
pub struct CraterCache {
    items: HashMap<String, CraterAsset>,
    requested: HashSet<String>,
}

impl CraterCache {
    pub fn insert(&mut self, crater_id: String, crater: RgbaBitmap, brink: Option<RgbaBitmap>) {
        self.items.insert(crater_id, CraterAsset { crater, brink });
    }

    pub fn get_or_request(&mut self, crater_id: &str, worker: &NetWorker) -> Option<&CraterAsset> {
        let id = crater_id.trim();
        if id.is_empty() || id == "0" {
            return None;
        }
        if self.items.contains_key(id) {
            return self.items.get(id);
        }
        if self.requested.insert(id.to_string()) {
            worker.send(NetCommand::LoadCrater(id.to_string()));
        }
        None
    }
}

/// Extracts named `SymbolClass` bitmaps from a Gunny UI SWF.
pub fn extract_swf_symbols(swf_bytes: &[u8], wanted: &[&str]) -> HashMap<String, RgbaBitmap> {
    let mut out = HashMap::new();
    let Some(offset) = find_swf_offset(swf_bytes) else {
        return out;
    };
    let Ok(swf_buf) = swf::decompress_swf(&swf_bytes[offset..]) else {
        return out;
    };
    let Ok(swf_file) = swf::parse_swf(&swf_buf) else {
        return out;
    };

    let wanted_set: HashSet<&str> = wanted.iter().copied().collect();
    let mut id_to_sym: HashMap<u16, String> = HashMap::new();
    for tag in &swf_file.tags {
        match tag {
            Tag::SymbolClass(list) => {
                for s in list {
                    let name = s.class_name.to_string_lossy(swf::UTF_8);
                    if wanted_set.contains(name.as_str()) {
                        id_to_sym.insert(s.id, name);
                    }
                }
            }
            Tag::ExportAssets(list) => {
                for s in list {
                    let name = s.name.to_string_lossy(swf::UTF_8);
                    if wanted_set.contains(name.as_str()) {
                        id_to_sym.insert(s.id, name);
                    }
                }
            }
            _ => {}
        }
    }

    if id_to_sym.is_empty() {
        return out;
    }

    for tag in &swf_file.tags {
        let (id, bmp_opt) = match tag {
            Tag::DefineBitsJpeg2 { id, jpeg_data } => (*id, decode_jpeg_rgba(jpeg_data, None)),
            Tag::DefineBitsJpeg3(j) => (j.id, decode_jpeg_rgba(j.data, Some(j.alpha_data))),
            Tag::DefineBitsLossless(l) => (l.id, decode_lossless_rgba(l)),
            _ => continue,
        };
        if let Some(sym) = id_to_sym.get(&id) {
            if let Some(bmp) = bmp_opt {
                out.insert(sym.clone(), bmp);
            }
        }
    }
    out
}

/// Extracts a sequence of animation frames from a combat/living/explosion SWF.
///
/// When `slice_sheet` is true and a bitmap is a horizontal sprite strip (`width >= height * 3`),
/// it is sliced into individual square-ish frames (e.g. `skill/1.swf` `798x95` -> 8 frames).
pub fn extract_swf_frames(
    swf_bytes: &[u8],
    min_dim: u32,
    max_frames: usize,
    slice_sheet: bool,
) -> Vec<RgbaBitmap> {
    let mut frames = Vec::new();
    let Some(offset) = find_swf_offset(swf_bytes) else {
        return frames;
    };
    let Ok(swf_buf) = swf::decompress_swf(&swf_bytes[offset..]) else {
        return frames;
    };
    let Ok(swf_file) = swf::parse_swf(&swf_buf) else {
        return frames;
    };

    for tag in &swf_file.tags {
        if frames.len() >= max_frames {
            break;
        }
        let candidate = match tag {
            Tag::DefineBitsJpeg2 { jpeg_data, .. } => decode_jpeg_rgba(jpeg_data, None),
            Tag::DefineBitsJpeg3(j) => decode_jpeg_rgba(j.data, Some(j.alpha_data)),
            Tag::DefineBitsLossless(l) => decode_lossless_rgba(l),
            _ => None,
        };
        let Some(bmp) = candidate else {
            continue;
        };
        if bmp.width < min_dim || bmp.height < min_dim {
            continue;
        }
        if slice_sheet && bmp.width >= bmp.height * 3 {
            let count = (bmp.width / bmp.height).clamp(2, max_frames as u32);
            let fw = bmp.width / count;
            let fh = bmp.height;
            for f in 0..count {
                let mut sub = vec![0u8; (fw * fh * 4) as usize];
                let mut has_opaque = false;
                for y in 0..fh {
                    let src_row = (y * bmp.width + f * fw) as usize * 4;
                    let dst_row = (y * fw) as usize * 4;
                    let row_bytes = (fw * 4) as usize;
                    if src_row + row_bytes <= bmp.pixels.len() {
                        let slice = &bmp.pixels[src_row..src_row + row_bytes];
                        if !has_opaque && slice.chunks_exact(4).any(|p| p[3] > 20) {
                            has_opaque = true;
                        }
                        sub[dst_row..dst_row + row_bytes].copy_from_slice(slice);
                    }
                }
                if has_opaque {
                    frames.push(RgbaBitmap {
                        width: fw,
                        height: fh,
                        pixels: sub,
                    });
                }
                if frames.len() >= max_frames {
                    break;
                }
            }
            if !frames.is_empty() {
                break;
            }
        } else {
            frames.push(bmp);
        }
    }
    frames
}

/// Extracts the Gunny Hall (`1000x600`) background bitmap from `hall.swf`.
pub fn extract_hall_background(swf_bytes: &[u8]) -> Option<RgbaBitmap> {
    let offset = find_swf_offset(swf_bytes)?;
    let swf_buf = swf::decompress_swf(&swf_bytes[offset..]).ok()?;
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

fn find_swf_offset(data: &[u8]) -> Option<usize> {
    if data.len() >= 3 && (&data[..3] == b"FWS" || &data[..3] == b"CWS" || &data[..3] == b"ZWS") {
        return Some(0);
    }
    data.windows(3)
        .position(|w| w == b"FWS" || w == b"CWS" || w == b"ZWS")
}

fn decode_jpeg_rgba(jpeg_data: &[u8], alpha_zlib: Option<&[u8]>) -> Option<RgbaBitmap> {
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

fn unpremultiply_into(dst: &mut [u8], r: u8, g: u8, b: u8, a: u8) {
    if a == 0 {
        dst[0] = 0;
        dst[1] = 0;
        dst[2] = 0;
        dst[3] = 0;
    } else if a == 255 {
        dst[0] = r;
        dst[1] = g;
        dst[2] = b;
        dst[3] = 255;
    } else {
        let af = a as u16;
        dst[0] = ((r as u16 * 255) / af).min(255) as u8;
        dst[1] = ((g as u16 * 255) / af).min(255) as u8;
        dst[2] = ((b as u16 * 255) / af).min(255) as u8;
        dst[3] = a;
    }
}

fn decode_lossless_rgba(l: &swf::DefineBitsLossless<'_>) -> Option<RgbaBitmap> {
    let mut dec = ZlibDecoder::new(l.data.as_ref());
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw).ok()?;
    let w = l.width as usize;
    let h = l.height as usize;
    let has_alpha = l.version == 2;
    let mut out = vec![0u8; w * h * 4];

    match l.format {
        swf::BitmapFormat::ColorMap8 { num_colors } => {
            let color_count = num_colors as usize + 1;
            let entry_size = if has_alpha { 4 } else { 3 };
            let palette_len = color_count * entry_size;
            if raw.len() < palette_len {
                return None;
            }
            let palette = &raw[..palette_len];
            let indices = &raw[palette_len..];
            let stride = (w + 3) & !3;
            for y in 0..h {
                for x in 0..w {
                    let idx = *indices.get(y * stride + x)? as usize;
                    let off = idx * entry_size;
                    if off + entry_size > palette.len() {
                        continue;
                    }
                    let d = (y * w + x) * 4;
                    if has_alpha {
                        unpremultiply_into(
                            &mut out[d..d + 4],
                            palette[off],
                            palette[off + 1],
                            palette[off + 2],
                            palette[off + 3],
                        );
                    } else {
                        out[d] = palette[off];
                        out[d + 1] = palette[off + 1];
                        out[d + 2] = palette[off + 2];
                        out[d + 3] = 255;
                    }
                }
            }
            Some(RgbaBitmap {
                width: l.width as u32,
                height: l.height as u32,
                pixels: out,
            })
        }
        swf::BitmapFormat::Rgb32 => {
            if raw.len() < w * h * 4 {
                return None;
            }
            for i in 0..(w * h) {
                let d = i * 4;
                if has_alpha {
                    unpremultiply_into(
                        &mut out[d..d + 4],
                        raw[d + 1],
                        raw[d + 2],
                        raw[d + 3],
                        raw[d],
                    );
                } else {
                    out[d] = raw[d + 1];
                    out[d + 1] = raw[d + 2];
                    out[d + 2] = raw[d + 3];
                    out[d + 3] = 255;
                }
            }
            Some(RgbaBitmap {
                width: l.width as u32,
                height: l.height as u32,
                pixels: out,
            })
        }
        swf::BitmapFormat::Rgb15 => {
            let stride = (w * 2 + 3) & !3;
            for y in 0..h {
                for x in 0..w {
                    let off = y * stride + x * 2;
                    if off + 2 > raw.len() {
                        continue;
                    }
                    let val = u16::from_be_bytes([raw[off], raw[off + 1]]);
                    let d = (y * w + x) * 4;
                    out[d] = (((val >> 10) & 0x1F) * 255 / 31) as u8;
                    out[d + 1] = (((val >> 5) & 0x1F) * 255 / 31) as u8;
                    out[d + 2] = ((val & 0x1F) * 255 / 31) as u8;
                    out[d + 3] = 255;
                }
            }
            Some(RgbaBitmap {
                width: l.width as u32,
                height: l.height as u32,
                pixels: out,
            })
        }
    }
}

/// Draws a bitmap scaled to fill `rect` if available in `atlas`.
pub fn paint_symbol(painter: &egui::Painter, atlas: &UiAtlasCache, sym: &str, rect: Rect, tint: Color32) -> bool {
    if let Some(tex) = atlas.get(sym) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(tex.id(), rect, uv, tint);
        true
    } else {
        false
    }
}

/// Small helper to paint a centered symbol at native or scaled size.
#[allow(dead_code)]
pub fn paint_symbol_centered(
    painter: &egui::Painter,
    atlas: &UiAtlasCache,
    sym: &str,
    center: Pos2,
    size: Vec2,
    tint: Color32,
) -> bool {
    let rect = Rect::from_center_size(center, size);
    paint_symbol(painter, atlas, sym, rect, tint)
}
