use std::collections::{HashMap, HashSet};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use crate::worker::{NetCommand, NetWorker, RgbaBitmap};

/// Standard DDTank character layer canvas size (`250x312`).
pub const AVATAR_W: u32 = 250;
pub const AVATAR_H: u32 = 312;

/// Generates ordered candidate resource URLs for each visible equipment layer in a DDTank `Style` string.
///
/// `Style` slot indices: `0=head, 1=glass, 2=hair, 3=eff, 4=cloth, 5=face, 6=arm, 7=suit, 8=wing`.
/// Returns layers in painter z-order (back to front): `cloth -> face -> hair -> head -> glass -> eff`.
pub fn style_layer_candidates(style: &str, male: bool) -> Vec<Vec<String>> {
    let gender = if male { "m" } else { "f" };
    let parts: Vec<&str> = style.split(',').collect();

    let pic_at = |idx: usize| -> Option<&str> {
        let raw = parts.get(idx)?.trim();
        if raw.is_empty() {
            return None;
        }
        let pic = raw.split('|').nth(1).unwrap_or("").trim();
        if pic.is_empty() || pic == "default" {
            None
        } else {
            Some(pic)
        }
    };

    // Order: cloth (4), face (5), hair (2), head (0), glass (1), eff (3)
    let order: [(usize, &str); 6] = [
        (4, "cloth"),
        (5, "face"),
        (2, "hair"),
        (0, "head"),
        (1, "glass"),
        (3, "eff"),
    ];

    let mut layers = Vec::new();
    for (idx, folder) in order {
        let Some(pic) = pic_at(idx) else {
            continue;
        };
        let mut cands = vec![format!("resource/image/equip/{gender}/{folder}/{pic}/1/show.png")];
        if folder == "hair" {
            cands.push(format!("resource/image/equip/{gender}/{folder}/{pic}/1/B/show.png"));
            cands.push(format!("resource/image/equip/{gender}/{folder}/{pic}/1/A/show.png"));
        }
        layers.push(cands);
    }

    // Fallback default look if Style was empty or unparseable
    if layers.is_empty() {
        layers.push(vec![format!(
            "resource/image/equip/{gender}/cloth/cloth1/1/show.png"
        )]);
        layers.push(vec![format!(
            "resource/image/equip/{gender}/face/face1/1/show.png"
        )]);
    }

    layers
}

/// Alpha-composites ordered equipment layers onto a `250x312` RGBA bitmap.
///
/// Horizontal sprite sheets (such as `face1/1/show.png` at `1000x312` = 4 frames) use frame 0 (`x: 0..250`).
pub fn composite_layers(layers: &[RgbaBitmap]) -> RgbaBitmap {
    let mut dst = vec![0u8; (AVATAR_W * AVATAR_H * 4) as usize];
    for layer in layers {
        let copy_w = layer.width.min(AVATAR_W);
        let copy_h = layer.height.min(AVATAR_H);
        let stride = layer.width as usize;
        for y in 0..copy_h as usize {
            for x in 0..copy_w as usize {
                let s_idx = (y * stride + x) * 4;
                let d_idx = (y * AVATAR_W as usize + x) * 4;
                if s_idx + 3 >= layer.pixels.len() || d_idx + 3 >= dst.len() {
                    continue;
                }
                let sa = layer.pixels[s_idx + 3] as u32;
                if sa == 0 {
                    continue;
                }
                if sa == 255 {
                    dst[d_idx..d_idx + 4].copy_from_slice(&layer.pixels[s_idx..s_idx + 4]);
                } else {
                    let da = dst[d_idx + 3] as u32;
                    let inv_sa = 255 - sa;
                    let out_a = sa + (da * inv_sa) / 255;
                    if out_a > 0 {
                        for c in 0..3 {
                            let sc = layer.pixels[s_idx + c] as u32;
                            let dc = dst[d_idx + c] as u32;
                            dst[d_idx + c] = (((sc * sa) + (dc * da * inv_sa) / 255) / out_a) as u8;
                        }
                        dst[d_idx + 3] = out_a as u8;
                    }
                }
            }
        }
    }
    RgbaBitmap {
        width: AVATAR_W,
        height: AVATAR_H,
        pixels: dst,
    }
}

/// GPU texture cache for composited character paper-doll sprites.
#[derive(Default)]
pub struct AvatarCache {
    textures: HashMap<String, TextureHandle>,
    pending_bitmaps: HashMap<String, RgbaBitmap>,
    requested: HashSet<String>,
}

impl AvatarCache {
    pub fn key(style: &str, male: bool) -> String {
        format!("{}:{style}", if male { "m" } else { "f" })
    }

    pub fn insert_bitmap(&mut self, key: String, bitmap: RgbaBitmap) {
        self.pending_bitmaps.insert(key, bitmap);
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (key, bmp) in self.pending_bitmaps.drain() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            let tex = ctx.load_texture(format!("avatar_{key}"), ci, TextureOptions::LINEAR);
            self.textures.insert(key, tex);
        }
    }

    /// Returns the cached texture if ready, or schedules an async background load once.
    pub fn get_or_request(
        &mut self,
        style: &str,
        male: bool,
        worker: &NetWorker,
    ) -> Option<&TextureHandle> {
        let key = Self::key(style, male);
        if self.textures.contains_key(&key) {
            return self.textures.get(&key);
        }
        if self.requested.insert(key.clone()) {
            worker.send(NetCommand::LoadAvatar {
                key,
                style: style.to_string(),
                male,
            });
        }
        None
    }
}

/// Generates candidate server paths for an item icon following DDTank's `PathManager.solveGoodsPath`.
pub fn item_icon_candidates(category_id: i32, pic: &str, male: bool) -> Vec<String> {
    let pic = pic.trim();
    if pic.is_empty() || pic == "default" {
        return Vec::new();
    }
    let primary = if male { "m" } else { "f" };
    let alt = if male { "f" } else { "m" };
    match category_id {
        1 => vec![
            format!("resource/image/equip/{primary}/head/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/head/{pic}/icon_1.png"),
        ],
        2 => vec![
            format!("resource/image/equip/{primary}/glass/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/glass/{pic}/icon_1.png"),
        ],
        3 => vec![
            format!("resource/image/equip/{primary}/hair/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/hair/{pic}/icon_1.png"),
        ],
        4 => vec![
            format!("resource/image/equip/{primary}/eff/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/eff/{pic}/icon_1.png"),
        ],
        5 => vec![
            format!("resource/image/equip/{primary}/cloth/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/cloth/{pic}/icon_1.png"),
        ],
        6 => vec![
            format!("resource/image/equip/{primary}/face/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/face/{pic}/icon_1.png"),
        ],
        7 | 27 => vec![format!("resource/image/arm/{pic}/1/icon.png")],
        8 | 28 => vec![format!("resource/image/equip/armlet/{pic}/icon.png")],
        9 | 29 => vec![format!("resource/image/equip/ring/{pic}/icon.png")],
        11 | 20 | 21 | 22 | 23 | 24 | 34 | 35 | 40 => {
            vec![format!("resource/image/unfrightprop/{pic}/icon.png")]
        }
        12 => vec![format!("resource/image/task/{pic}/icon.png")],
        13 => vec![
            format!("resource/image/equip/{primary}/suits/{pic}/icon_1.png"),
            format!("resource/image/equip/{alt}/suits/{pic}/icon_1.png"),
        ],
        14 => vec![format!("resource/image/equip/necklace/{pic}/icon.png")],
        15 => vec![format!("resource/image/equip/wing/{pic}/icon.png")],
        16 => vec![format!("resource/image/specialprop/chatBall/{pic}/icon.png")],
        17 | 31 => vec![format!("resource/image/equip/offhand/{pic}/icon.png")],
        18 => vec![format!("resource/image/cardbox/{pic}/icon.png")],
        26 => vec![format!("resource/image/card/{pic}/icon.jpg")],
        30 => vec![format!("resource/image/equip/recover/{pic}/icon.png")],
        32 | 33 => vec![format!("resource/image/farm/Crops/{pic}/seed.png")],
        50 => vec![format!("resource/image/petequip/arm/{pic}/icon.png")],
        51 => vec![format!("resource/image/petequip/hat/{pic}/icon.png")],
        52 => vec![format!("resource/image/petequip/cloth/{pic}/icon.png")],
        _ => vec![
            format!("resource/image/prop/{pic}/icon.png"),
            format!("resource/image/unfrightprop/{pic}/icon.png"),
        ],
    }
}

/// GPU texture cache for item icon thumbnails (`icon.png` / `icon_1.png`).
#[derive(Default)]
pub struct IconCache {
    textures: HashMap<i32, TextureHandle>,
    pending_bitmaps: HashMap<i32, RgbaBitmap>,
    requested: HashSet<i32>,
}

impl IconCache {
    pub fn insert_bitmap(&mut self, template_id: i32, bitmap: RgbaBitmap) {
        self.pending_bitmaps.insert(template_id, bitmap);
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (tpl_id, bmp) in self.pending_bitmaps.drain() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            let tex = ctx.load_texture(format!("item_icon_{tpl_id}"), ci, TextureOptions::LINEAR);
            self.textures.insert(tpl_id, tex);
        }
    }

    pub fn get_or_request(
        &mut self,
        template_id: i32,
        category_id: i32,
        pic: &str,
        male: bool,
        worker: &NetWorker,
    ) -> Option<&TextureHandle> {
        if self.textures.contains_key(&template_id) {
            return self.textures.get(&template_id);
        }
        if !pic.is_empty() && self.requested.insert(template_id) {
            worker.send(NetCommand::LoadItemIcon {
                template_id,
                category_id,
                pic: pic.to_string(),
                male,
            });
        }
        None
    }
}

/// GPU texture cache for map preview thumbnails (`samll_map.png`).
#[derive(Default)]
pub struct MapThumbCache {
    textures: HashMap<i32, TextureHandle>,
    pending_bitmaps: HashMap<i32, RgbaBitmap>,
    requested: HashSet<i32>,
}

impl MapThumbCache {
    pub fn insert_bitmap(&mut self, map_id: i32, bitmap: RgbaBitmap) {
        self.pending_bitmaps.insert(map_id, bitmap);
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (map_id, bmp) in self.pending_bitmaps.drain() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            let tex = ctx.load_texture(format!("map_thumb_{map_id}"), ci, TextureOptions::LINEAR);
            self.textures.insert(map_id, tex);
        }
    }

    pub fn get_or_request(&mut self, map_id: i32, worker: &NetWorker) -> Option<&TextureHandle> {
        if map_id <= 0 {
            return None;
        }
        if self.textures.contains_key(&map_id) {
            return self.textures.get(&map_id);
        }
        if self.requested.insert(map_id) {
            worker.send(NetCommand::LoadMapThumb(map_id));
        }
        None
    }
}

/// GPU texture cache for PvE monster/boss sprites extracted from `resource/image/game/living/*.swf`.
#[derive(Default)]
pub struct NpcSpriteCache {
    textures: HashMap<String, TextureHandle>,
    pending_bitmaps: HashMap<String, RgbaBitmap>,
    requested: HashSet<String>,
}

impl NpcSpriteCache {
    pub fn insert_bitmap(&mut self, model_id: String, bitmap: RgbaBitmap) {
        self.pending_bitmaps.insert(model_id, bitmap);
    }

    pub fn sync(&mut self, ctx: &egui::Context) {
        for (model_id, bmp) in self.pending_bitmaps.drain() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            let tex = ctx.load_texture(format!("npc_{model_id}"), ci, TextureOptions::LINEAR);
            self.textures.insert(model_id, tex);
        }
    }

    pub fn get_or_request(&mut self, model_id: &str, worker: &NetWorker) -> Option<&TextureHandle> {
        let key = model_id.trim();
        if key.is_empty() {
            return None;
        }
        if self.textures.contains_key(key) {
            return self.textures.get(key);
        }
        if self.requested.insert(key.to_string()) {
            worker.send(NetCommand::LoadNpcSprite(key.to_string()));
        }
        None
    }
}


