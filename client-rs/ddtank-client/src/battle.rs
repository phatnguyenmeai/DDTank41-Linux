use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use ddtank_data::GameData;
use ddtank_proto::{bomb_action, BattleEvent, PlayerBattleResult};
use eframe::egui::{
    self, Color32, ColorImage, Pos2, Rect, RichText, Stroke, TextureHandle, TextureOptions, Vec2,
};

use crate::avatar::{AvatarCache, IconCache};
use crate::ui_assets::{paint_symbol, AnimCache, CraterAsset, CraterCache, UiAtlasCache};
use crate::worker::{NetCommand, NetWorker, RgbaBitmap};

#[derive(Debug, Clone)]
pub struct Fighter {
    pub living_id: i32,
    #[allow(dead_code)]
    pub player_id: i32,
    pub nickname: String,
    pub sex: bool,
    pub style: String,
    pub model_id: String,
    pub is_npc: bool,
    pub team: i32,
    pub x: f32,
    pub y: f32,
    pub direction: i32,
    pub blood: i32,
    pub max_blood: i32,
    pub energy: i32,
    pub dander: i32,
    pub is_living: bool,
}

#[derive(Debug, Clone)]
struct ShotVisual {
    start_x: f32,
    start_y: f32,
    vx: f32,
    vy: f32,
    impact: Option<(f32, f32)>,
    duration_s: f32,
    started_at: Instant,
    radii: f32,
    blast_key: Option<String>,
}

#[derive(Debug, Clone)]
struct DamagePopup {
    x: f32,
    y: f32,
    text: String,
    is_crit: bool,
    started_at: Instant,
}

#[derive(Debug, Clone)]
struct FlippedCard {
    template_id: i32,
    count: i32,
    is_auto: bool,
}

pub struct BattleState {
    pub map_id: i32,
    pub map_name: String,
    pub map_w: f32,
    pub map_h: f32,
    pub wind: f32,
    pub turn_index: i32,
    pub turn_deadline: Option<Instant>,
    pub active_living_id: i32,
    pub my_living_id: Option<i32>,
    pub fighters: HashMap<i32, Fighter>,
    // Real map textures + CPU destructible foreground buffer + indestructible dead.png layer
    back_pending: Option<RgbaBitmap>,
    back_tex: Option<TextureHandle>,
    dead_pending: Option<RgbaBitmap>,
    dead_tex: Option<TextureHandle>,
    fore_bitmap: Option<RgbaBitmap>,
    fore_dirty: bool,
    fore_tex: Option<TextureHandle>,
    // Fallback craters when fore.png is unavailable
    craters: Vec<(f32, f32, f32)>,
    shots: Vec<ShotVisual>,
    popups: Vec<DamagePopup>,
    pow_fx_started_at: Option<Instant>,
    started_at: Instant,
    // Smooth 2D camera (horizontal pan in world coordinates)
    cam_x: f32,
    cam_manual_until: Option<Instant>,
    // Aim & Power controls (with Gunny previous-shot marker!)
    pub aim_angle: i32,
    pub aim_power: f32,
    last_power: Option<f32>,
    charging: bool,
    // Post-match result & reward card flip
    pub game_over: bool,
    pub results: Vec<PlayerBattleResult>,
    flipped_cards: HashMap<u8, FlippedCard>,
    // M8 PvE mission banner & NPC speech bubbles
    pub mission_banner: Option<String>,
    speech_bubbles: HashMap<i32, (String, Instant)>,
    pub log: VecDeque<String>,
}

impl Default for BattleState {
    fn default() -> Self {
        Self {
            map_id: 0,
            map_name: "Đang tải bản đồ...".into(),
            map_w: 1600.0,
            map_h: 800.0,
            wind: 0.0,
            turn_index: 0,
            turn_deadline: None,
            active_living_id: -1,
            my_living_id: None,
            fighters: HashMap::new(),
            back_pending: None,
            back_tex: None,
            dead_pending: None,
            dead_tex: None,
            fore_bitmap: None,
            fore_dirty: false,
            fore_tex: None,
            craters: Vec::new(),
            shots: Vec::new(),
            popups: Vec::new(),
            pow_fx_started_at: None,
            started_at: Instant::now(),
            cam_x: 0.0,
            cam_manual_until: None,
            aim_angle: 45,
            aim_power: 50.0,
            last_power: None,
            charging: false,
            game_over: false,
            results: Vec::new(),
            flipped_cards: HashMap::new(),
            mission_banner: None,
            speech_bubbles: HashMap::new(),
            log: VecDeque::with_capacity(60),
        }
    }
}

impl BattleState {
    fn push_log(&mut self, msg: String) {
        if self.log.len() >= 60 {
            self.log.pop_front();
        }
        self.log.push_back(msg);
    }

    pub fn is_my_turn(&self) -> bool {
        !self.game_over && self.my_living_id.is_some_and(|id| id == self.active_living_id)
    }

    pub fn set_map_assets(
        &mut self,
        map_id: i32,
        back: Option<RgbaBitmap>,
        fore: Option<RgbaBitmap>,
        dead: Option<RgbaBitmap>,
    ) {
        self.map_id = map_id;
        self.back_pending = back;
        self.back_tex = None;
        self.dead_tex = None;
        if let Some(d) = &dead {
            if fore.is_none() {
                self.map_w = d.width as f32;
                self.map_h = d.height as f32;
                self.push_log(format!("Đã tải địa hình cứng {}x{}.", self.map_w, self.map_h));
            }
        }
        self.dead_pending = dead;
        if let Some(f) = fore {
            self.map_w = f.width as f32;
            self.map_h = f.height as f32;
            self.fore_bitmap = Some(f);
            self.fore_dirty = true;
            self.fore_tex = None;
            self.push_log(format!(
                "Đã tải địa hình thật {}x{} (phá huỷ được).",
                self.map_w, self.map_h
            ));
        }
    }

    /// Carves a crater out of the CPU `fore.png` buffer using real `crater.png` + `craterbrink.png` when available,
    /// falling back to a circular hole otherwise.
    fn carve_crater(&mut self, cx: f32, cy: f32, radius: f32, asset: Option<&CraterAsset>) {
        let Some(fore) = self.fore_bitmap.as_mut() else {
            self.craters.push((cx, cy, radius));
            return;
        };
        let fw = fore.width as i32;
        let fh = fore.height as i32;

        if let Some(ca) = asset {
            // 1) Carve jagged alpha mask from crater.png
            let cw = ca.crater.width as i32;
            let ch = ca.crater.height as i32;
            let ox = cx.round() as i32 - cw / 2;
            let oy = cy.round() as i32 - ch / 2;
            for sy in 0..ch {
                let dy = oy + sy;
                if dy < 0 || dy >= fh {
                    continue;
                }
                for sx in 0..cw {
                    let dx = ox + sx;
                    if dx < 0 || dx >= fw {
                        continue;
                    }
                    let s_idx = (sy * cw + sx) as usize * 4;
                    if s_idx + 3 < ca.crater.pixels.len() && ca.crater.pixels[s_idx + 3] > 128 {
                        let d_idx = (dy * fw + dx) as usize * 4;
                        if d_idx + 3 < fore.pixels.len() {
                            fore.pixels[d_idx + 3] = 0;
                        }
                    }
                }
            }
            // 2) Stamp charred craterbrink.png onto remaining opaque foreground terrain pixels
            if let Some(brink) = &ca.brink {
                let bw = brink.width as i32;
                let bh = brink.height as i32;
                let bx0 = cx.round() as i32 - bw / 2;
                let by0 = cy.round() as i32 - bh / 2;
                for sy in 0..bh {
                    let dy = by0 + sy;
                    if dy < 0 || dy >= fh {
                        continue;
                    }
                    for sx in 0..bw {
                        let dx = bx0 + sx;
                        if dx < 0 || dx >= fw {
                            continue;
                        }
                        let d_idx = (dy * fw + dx) as usize * 4;
                        if d_idx + 3 >= fore.pixels.len() || fore.pixels[d_idx + 3] == 0 {
                            continue;
                        }
                        let s_idx = (sy * bw + sx) as usize * 4;
                        if s_idx + 3 >= brink.pixels.len() {
                            continue;
                        }
                        let sa = brink.pixels[s_idx + 3] as u32;
                        if sa == 0 {
                            continue;
                        }
                        let inv = 255 - sa;
                        for c in 0..3 {
                            let sc = brink.pixels[s_idx + c] as u32;
                            let dc = fore.pixels[d_idx + c] as u32;
                            fore.pixels[d_idx + c] = ((sc * sa + dc * inv) / 255) as u8;
                        }
                    }
                }
            }
            self.fore_dirty = true;
            return;
        }

        // Circular fallback
        let r = radius.max(12.0);
        let r2 = r * r;
        let x0 = ((cx - r).floor() as i32).max(0) as u32;
        let x1 = ((cx + r).ceil() as i32).min(fore.width as i32 - 1) as u32;
        let y0 = ((cy - r).floor() as i32).max(0) as u32;
        let y1 = ((cy + r).ceil() as i32).min(fore.height as i32 - 1) as u32;
        let w = fore.width;
        for y in y0..=y1 {
            let dy = y as f32 - cy;
            let dy2 = dy * dy;
            let row = (y * w) as usize;
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                if dx * dx + dy2 <= r2 {
                    let idx = (row + x as usize) * 4;
                    if idx + 3 < fore.pixels.len() {
                        fore.pixels[idx + 3] = 0;
                    }
                }
            }
        }
        self.fore_dirty = true;
    }

    fn sync_textures(&mut self, ctx: &egui::Context) {
        if let Some(back) = self.back_pending.take() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [back.width as usize, back.height as usize],
                &back.pixels,
            );
            self.back_tex = Some(ctx.load_texture("map_back", ci, TextureOptions::LINEAR));
        }
        if let Some(dead) = self.dead_pending.take() {
            let ci = ColorImage::from_rgba_unmultiplied(
                [dead.width as usize, dead.height as usize],
                &dead.pixels,
            );
            self.dead_tex = Some(ctx.load_texture("map_dead", ci, TextureOptions::LINEAR));
        }
        if self.fore_dirty {
            self.fore_dirty = false;
            if let Some(fore) = &self.fore_bitmap {
                let ci = ColorImage::from_rgba_unmultiplied(
                    [fore.width as usize, fore.height as usize],
                    &fore.pixels,
                );
                if let Some(tex) = self.fore_tex.as_mut() {
                    tex.set(ci, TextureOptions::LINEAR);
                } else {
                    self.fore_tex = Some(ctx.load_texture("map_fore", ci, TextureOptions::LINEAR));
                }
            }
        }
    }

    pub fn apply_event(
        &mut self,
        evt: BattleEvent,
        my_player_id: Option<i32>,
        game_data: Option<&GameData>,
        worker: &NetWorker,
        anims: &mut AnimCache,
        crater_cache: &mut CraterCache,
    ) {
        match evt {
            BattleEvent::GameCreate { players, .. } => {
                self.fighters.clear();
                self.craters.clear();
                self.shots.clear();
                self.popups.clear();
                self.results.clear();
                self.flipped_cards.clear();
                self.game_over = false;
                self.my_living_id = None;
                self.back_tex = None;
                self.dead_tex = None;
                self.dead_pending = None;
                self.fore_tex = None;
                self.fore_bitmap = None;
                self.mission_banner = None;
                self.speech_bubbles.clear();
                self.pow_fx_started_at = None;
                self.last_power = None;
                self.cam_x = 0.0;
                for p in players {
                    if my_player_id == Some(p.player_id) {
                        self.my_living_id = Some(p.living_id);
                    }
                    self.fighters.insert(
                        p.living_id,
                        Fighter {
                            living_id: p.living_id,
                            player_id: p.player_id,
                            nickname: p.nickname,
                            sex: p.sex,
                            style: p.style,
                            model_id: String::new(),
                            is_npc: false,
                            team: p.team,
                            x: 400.0,
                            y: 400.0,
                            direction: if p.team == 1 { 1 } else { -1 },
                            blood: p.max_blood,
                            max_blood: p.max_blood.max(1),
                            energy: 240,
                            dander: 0,
                            is_living: true,
                        },
                    );
                }
                self.push_log(format!("Tạo trận đấu ({} người chơi).", self.fighters.len()));
            }
            BattleEvent::GameLoad { map_id, .. } => {
                self.map_id = map_id;
                if let Some(m) = game_data.and_then(|d| d.maps.get(&map_id)) {
                    self.map_name = m.name.clone();
                    if self.fore_bitmap.is_none() && self.dead_pending.is_none() {
                        if m.foreground_width > 0 {
                            self.map_w = m.foreground_width as f32;
                        } else if m.dead_width > 0 {
                            self.map_w = m.dead_width as f32;
                        }
                        if m.foreground_height > 0 {
                            self.map_h = m.foreground_height as f32;
                        } else if m.dead_height > 0 {
                            self.map_h = m.dead_height as f32;
                        }
                    }
                } else {
                    self.map_name = format!("Map #{map_id}");
                }
                self.push_log(format!(
                    "Đang tải {} ({}x{}) — đã báo 100%.",
                    self.map_name, self.map_w, self.map_h
                ));
            }
            BattleEvent::LoadProgress {
                progress,
                player_id,
                ..
            } => {
                self.push_log(format!("Người chơi #{player_id} tải {progress}%"));
            }
            BattleEvent::StartGame { fighters } => {
                for f in fighters {
                    let entry = self.fighters.entry(f.living_id).or_insert_with(|| Fighter {
                        living_id: f.living_id,
                        player_id: f.living_id,
                        nickname: format!("Fighter #{}", f.living_id),
                        sex: true,
                        style: String::new(),
                        model_id: String::new(),
                        is_npc: false,
                        team: f.team,
                        x: f.x as f32,
                        y: f.y as f32,
                        direction: f.direction,
                        blood: f.blood,
                        max_blood: f.max_blood.max(1),
                        energy: 240,
                        dander: f.dander,
                        is_living: true,
                    });
                    entry.x = f.x as f32;
                    entry.y = f.y as f32;
                    entry.direction = if f.direction >= 0 { 1 } else { -1 };
                    entry.blood = f.blood;
                    entry.max_blood = f.max_blood.max(1);
                    entry.dander = f.dander;
                    entry.team = f.team;
                }
                self.push_log("Trận đấu bắt đầu!".into());
            }
            BattleEvent::NextTurn {
                active_living_id,
                wind,
                turn_time,
                turn_index,
                players,
            } => {
                self.active_living_id = active_living_id;
                self.wind = wind;
                self.turn_index = turn_index;
                self.turn_deadline = if turn_time > 0 {
                    Some(Instant::now() + Duration::from_secs(turn_time as u64))
                } else {
                    None
                };
                self.charging = false;
                for p in players {
                    if let Some(f) = self.fighters.get_mut(&p.living_id) {
                        f.is_living = p.is_living;
                        f.x = p.x as f32;
                        f.y = p.y as f32;
                        f.blood = p.blood;
                        f.energy = p.energy;
                        f.dander = p.dander;
                    }
                }
                let who = self
                    .fighters
                    .get(&active_living_id)
                    .map(|f| f.nickname.clone())
                    .unwrap_or_else(|| format!("#{active_living_id}"));
                self.push_log(format!("Lượt #{turn_index}: {who} (Gió {wind:+.1})"));
            }
            BattleEvent::Direction {
                living_id,
                direction,
            } => {
                if let Some(f) = self.fighters.get_mut(&living_id) {
                    f.direction = if direction >= 0 { 1 } else { -1 };
                }
            }
            BattleEvent::Dander { living_id, dander } => {
                if let Some(f) = self.fighters.get_mut(&living_id) {
                    if f.dander >= 200 && dander == 0 {
                        self.pow_fx_started_at = Some(Instant::now());
                    }
                    f.dander = dander;
                }
            }
            BattleEvent::PlayerMove {
                living_id,
                x,
                y,
                dir,
                is_living,
                ..
            } => {
                if let Some(f) = self.fighters.get_mut(&living_id) {
                    f.x = x as f32;
                    f.y = y as f32;
                    f.direction = if dir == 1 { 1 } else { -1 };
                    f.is_living = is_living;
                }
            }
            BattleEvent::Fire {
                shooter_living_id,
                wind,
                bombs,
            } => {
                self.wind = wind;
                for b in bombs {
                    let ball_info = game_data.and_then(|d| d.balls.get(&b.ball_id));
                    let blast_id = ball_info
                        .map(|bi| bi.bomb_particle.trim())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("50");
                    let blast_key = format!("blast:{blast_id}");
                    anims.request_once(
                        &blast_key,
                        format!("resource/image/bomb/bullet/bullet{blast_id}.swf"),
                        format!("cache/combat/bullet{blast_id}.swf"),
                        false,
                        worker,
                    );
                    let crater_id = ball_info
                        .map(|bi| bi.crater.trim())
                        .filter(|s| !s.is_empty() && *s != "0")
                        .unwrap_or("50");

                    let mut impact = None;
                    let mut max_ms = 800;
                    for act in &b.actions {
                        max_ms = max_ms.max(act.time_ms);
                        match act.kind {
                            bomb_action::BOMB => {
                                impact = Some((act.p1 as f32, act.p2 as f32));
                                if b.dig_map {
                                    let ca = crater_cache.get_or_request(crater_id, worker);
                                    self.carve_crater(
                                        act.p1 as f32,
                                        act.p2 as f32,
                                        b.radii.max(20) as f32,
                                        ca,
                                    );
                                }
                            }
                            bomb_action::KILL_PLAYER => {
                                let target_id = act.p1;
                                let dmg = act.p2;
                                let crit = act.p3 != 0;
                                if let Some(target) = self.fighters.get(&target_id) {
                                    self.popups.push(DamagePopup {
                                        x: target.x,
                                        y: target.y - 40.0,
                                        text: if crit {
                                            format!("-{dmg} CHÍ MẠNG!")
                                        } else {
                                            format!("-{dmg}")
                                        },
                                        is_crit: crit,
                                        started_at: Instant::now(),
                                    });
                                }
                                self.push_log(format!(
                                    "Trúng #{target_id}: -{dmg} HP{}",
                                    if crit { " (CHÍ MẠNG!)" } else { "" }
                                ));
                            }
                            _ => {}
                        }
                    }
                    self.shots.push(ShotVisual {
                        start_x: b.x as f32,
                        start_y: b.y as f32,
                        vx: b.vx as f32,
                        vy: b.vy as f32,
                        impact,
                        duration_s: (max_ms as f32 / 1000.0).clamp(0.4, 4.0),
                        started_at: Instant::now(),
                        radii: b.radii.max(20) as f32,
                        blast_key: Some(blast_key),
                    });
                }
                let who = self
                    .fighters
                    .get(&shooter_living_id)
                    .map(|f| f.nickname.clone())
                    .unwrap_or_else(|| format!("#{shooter_living_id}"));
                self.push_log(format!("{who} đã khai hoả!"));
            }
            BattleEvent::Health {
                living_id,
                blood,
                delta,
                ..
            } => {
                if let Some(f) = self.fighters.get_mut(&living_id) {
                    f.blood = blood;
                    if blood <= 0 {
                        f.is_living = false;
                    }
                }
                self.push_log(format!("HP #{living_id}: {blood} (Δ {delta})"));
            }
            BattleEvent::TakeCard {
                is_auto,
                index,
                template_id,
                count,
            } => {
                self.flipped_cards.insert(
                    index,
                    FlippedCard {
                        template_id,
                        count,
                        is_auto,
                    },
                );
            }
            BattleEvent::AddLiving {
                living_id,
                name,
                model_id,
                x,
                y,
                blood,
                max_blood,
                team,
                direction,
                ..
            } => {
                self.push_log(format!("Xuất hiện quái/boss: {name} (HP {blood}/{max_blood})"));
                self.fighters.insert(
                    living_id,
                    Fighter {
                        living_id,
                        player_id: living_id,
                        nickname: name,
                        sex: true,
                        style: String::new(),
                        model_id,
                        is_npc: true,
                        team,
                        x: x as f32,
                        y: y as f32,
                        direction,
                        blood,
                        max_blood: max_blood.max(1),
                        energy: 0,
                        dander: 0,
                        is_living: blood > 0,
                    },
                );
            }
            BattleEvent::LivingMoveTo {
                living_id,
                to_x,
                to_y,
            } => {
                if let Some(f) = self.fighters.get_mut(&living_id) {
                    f.x = to_x as f32;
                    f.y = to_y as f32;
                }
            }
            BattleEvent::LivingSay { living_id, message } => {
                self.speech_bubbles
                    .insert(living_id, (message.clone(), Instant::now()));
                self.push_log(format!("[#{living_id}]: {message}"));
            }
            BattleEvent::MissionInfo {
                name,
                description,
                session_id,
                total_missions,
                total_turn,
                total_count,
                ..
            } => {
                let banner = format!(
                    "Ải {session_id}/{total_missions}: {name} — {description} (Mục tiêu: {total_count}, Lượt tối đa: {total_turn})"
                );
                self.push_log(banner.clone());
                self.mission_banner = Some(banner);
            }
            BattleEvent::MissionPrepare => {
                self.push_log("Đang chuẩn bị sang ải tiếp theo...".into());
            }
            BattleEvent::MissionOver => {
                self.push_log("Hoàn thành ải PvE!".into());
            }
            BattleEvent::GameOver { results } => {
                self.game_over = true;
                self.results = results;
                self.turn_deadline = None;
                self.push_log("Trận đấu kết thúc!".into());
            }
            BattleEvent::Other(_) => {}
        }
    }

    fn draw_angle_wheel(ui: &mut egui::Ui, ui_atlas: &UiAtlasCache, angle: i32, dir: i32) {
        let size = Vec2::splat(70.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter();
        let center = rect.center();
        let r = 30.0;

        let drew_swf = paint_symbol(p, ui_atlas, "asset.game.angle.halfround", rect, Color32::WHITE);
        paint_symbol(p, ui_atlas, "asset.game.angle.dail", rect.shrink(3.0), Color32::WHITE);
        if !drew_swf {
            p.circle_filled(center, r, Color32::from_rgb(18, 28, 48));
            p.circle_stroke(center, r, Stroke::new(2.0_f32, Color32::from_rgb(212, 161, 67)));
            p.line_segment(
                [Pos2::new(center.x - r + 4.0, center.y), Pos2::new(center.x + r - 4.0, center.y)],
                Stroke::new(1.0_f32, Color32::from_rgb(90, 110, 145)),
            );
        }
        // Aim needle
        let rad = (angle as f32).to_radians();
        let dir_f = if dir >= 0 { 1.0 } else { -1.0 };
        let tip = Pos2::new(
            center.x + dir_f * rad.cos() * (r - 3.0),
            center.y - rad.sin() * (r - 3.0),
        );
        p.line_segment([center, tip], Stroke::new(2.8_f32, Color32::from_rgb(255, 85, 60)));
        if !paint_symbol(
            p,
            ui_atlas,
            "asset.game.arrowCenterAsset",
            Rect::from_center_size(center, Vec2::splat(11.0)),
            Color32::WHITE,
        ) {
            p.circle_filled(center, 3.5, Color32::from_rgb(255, 224, 110));
        }
        p.text(
            Pos2::new(center.x, center.y + 15.0),
            egui::Align2::CENTER_CENTER,
            format!("{angle}°"),
            egui::FontId::proportional(13.0),
            Color32::from_rgb(255, 240, 160),
        );
    }

    /// Renders the M14+M15 Gunny battle screen with real SWF HUD, projectiles, multi-frame explosions, POW & NPC animations.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        worker: &NetWorker,
        game_data: Option<&GameData>,
        avatars: &mut AvatarCache,
        icons: &mut IconCache,
        ui_atlas: &UiAtlasCache,
        anims: &mut AnimCache,
    ) -> bool {
        self.sync_textures(ctx);

        let now = Instant::now();
        let battle_t = now.duration_since(self.started_at).as_secs_f32();
        self.shots
            .retain(|s| now.duration_since(s.started_at).as_secs_f32() < s.duration_s + 0.85);
        self.popups
            .retain(|p| now.duration_since(p.started_at).as_secs_f32() < 1.8);
        self.speech_bubbles
            .retain(|_, (_, ts)| now.duration_since(*ts).as_secs_f32() < 4.0);
        if self
            .pow_fx_started_at
            .is_some_and(|t| now.duration_since(t).as_secs_f32() >= 1.5)
        {
            self.pow_fx_started_at = None;
        }
        // Keep animating NPCs, shots, POW, popups, and turn timer smoothly
        if !self.shots.is_empty()
            || !self.popups.is_empty()
            || !self.speech_bubbles.is_empty()
            || self.pow_fx_started_at.is_some()
            || self.fighters.values().any(|f| f.is_npc && f.is_living)
            || self.charging
            || self.turn_deadline.is_some()
        {
            ctx.request_repaint();
        }

        let mut return_to_room = false;

        // Top Gunny Battle Bar with real `game.swf` Wind & Countdown badges
        ui.horizontal(|ui| {
            ui.strong(
                RichText::new(format!("⚔ {}", self.map_name))
                    .size(15.0)
                    .color(Color32::from_rgb(255, 226, 120)),
            );
            ui.separator();
            if let Some(tex) = ui_atlas.get("asset.game.vaneTitleAsset") {
                ui.image((tex.id(), Vec2::new(27.0, 18.0)));
            }
            let wind_dir = if self.wind > 0.05 {
                format!("{:.1} →", self.wind.abs())
            } else if self.wind < -0.05 {
                format!("← {:.1}", self.wind.abs())
            } else {
                "0.0".into()
            };
            ui.strong(RichText::new(wind_dir).size(14.0).color(Color32::from_rgb(130, 225, 255)));
            ui.separator();
            ui.label(format!("Lượt #{}", self.turn_index));
            if let Some(dl) = self.turn_deadline {
                let rem = dl.saturating_duration_since(now).as_secs();
                let (c_rect, _) = ui.allocate_exact_size(Vec2::new(46.0, 28.0), egui::Sense::hover());
                let cp = ui.painter();
                paint_symbol(cp, ui_atlas, "asset.game.gameCountDown.bg", c_rect, Color32::WHITE);
                let t_col = if rem <= 3 {
                    Color32::from_rgb(255, 85, 85)
                } else {
                    Color32::from_rgb(255, 235, 135)
                };
                cp.text(
                    c_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{rem}s"),
                    egui::FontId::proportional(14.0),
                    t_col,
                );
            }
            ui.separator();
            if self.game_over {
                ui.colored_label(Color32::from_rgb(255, 210, 80), "★ KẾT THÚC");
                if ui.button("Quay lại phòng chờ").clicked() {
                    return_to_room = true;
                }
            } else if self.is_my_turn() {
                ui.colored_label(Color32::from_rgb(80, 235, 115), "● LƯỢT CỦA BẠN");
            } else {
                ui.label("Đang chờ lượt đối thủ...");
            }
        });

        // 2D Battle Canvas with Smooth Camera + Screen Shake + Minimap
        let canvas_h = (ui.available_height() - 122.0).max(340.0);
        let avail = Vec2::new(ui.available_width(), canvas_h);
        let (rect, _resp) = ui.allocate_exact_size(avail, egui::Sense::hover());
        let painter = ui.painter_at(rect);

        // Subtle screen shake during POW or active explosion
        let shake_offset = if let Some(pt) = self.pow_fx_started_at {
            let age = now.duration_since(pt).as_secs_f32();
            if age < 0.45 {
                let amp = (1.0 - age / 0.45) * 6.0;
                Vec2::new((age * 70.0).sin() * amp, (age * 55.0).cos() * amp)
            } else {
                Vec2::ZERO
            }
        } else {
            Vec2::ZERO
        };
        let draw_rect = rect.translate(shake_offset);

        // Compute horizontal camera viewport in world coordinates
        let scale_y = rect.height() / self.map_h.max(1.0);
        let view_w_world = (rect.width() / scale_y.max(0.01)).min(self.map_w);
        let max_cam_x = (self.map_w - view_w_world).max(0.0);

        let manual_active = self.cam_manual_until.is_some_and(|t| t > now);
        if !manual_active {
            let focus_x = if let Some(s) = self.shots.last() {
                let elapsed = now.duration_since(s.started_at).as_secs_f32();
                let t = (elapsed / s.duration_s).clamp(0.0, 1.0);
                if let Some((ix, _)) = s.impact {
                    s.start_x + (ix - s.start_x) * t
                } else {
                    s.start_x + s.vx * elapsed * 0.5
                }
            } else if let Some(f) = self.fighters.get(&self.active_living_id) {
                f.x
            } else if let Some(me) = self.my_living_id.and_then(|id| self.fighters.get(&id)) {
                me.x
            } else {
                self.map_w * 0.5
            };
            let target_cam = (focus_x - view_w_world * 0.5).clamp(0.0, max_cam_x);
            self.cam_x += (target_cam - self.cam_x) * 0.14;
            if (target_cam - self.cam_x).abs() > 1.0 {
                ctx.request_repaint();
            }
        }
        self.cam_x = self.cam_x.clamp(0.0, max_cam_x);

        let u0 = self.cam_x / self.map_w.max(1.0);
        let u1 = (self.cam_x + view_w_world) / self.map_w.max(1.0);
        let view_uv = Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u1, 1.0));
        let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

        if let Some(back_tex) = &self.back_tex {
            painter.image(back_tex.id(), draw_rect, full_uv, Color32::WHITE);
        } else {
            painter.rect_filled(draw_rect, 4.0, Color32::from_rgb(24, 34, 52));
        }

        let to_screen = |wx: f32, wy: f32| -> Pos2 {
            Pos2::new(
                draw_rect.left() + (wx - self.cam_x) * scale_y,
                draw_rect.top() + wy * scale_y,
            )
        };

        if let Some(dead_tex) = &self.dead_tex {
            painter.image(dead_tex.id(), draw_rect, view_uv, Color32::WHITE);
        }
        if let Some(fore_tex) = &self.fore_tex {
            painter.image(fore_tex.id(), draw_rect, view_uv, Color32::WHITE);
        } else if self.dead_tex.is_none() {
            let ground_y = draw_rect.bottom() - draw_rect.height() * 0.22;
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(draw_rect.left(), ground_y), draw_rect.max),
                0.0,
                Color32::from_rgb(48, 62, 54),
            );
            for &(cx, cy, cr) in &self.craters {
                painter.circle_filled(
                    to_screen(cx, cy),
                    (cr * scale_y).max(4.0),
                    Color32::from_rgb(24, 34, 52),
                );
            }
        }

        // PvE Mission Info Banner overlay inside top-left of canvas using `asset.game.missionInfoBG2Asset`
        if let Some(banner) = &self.mission_banner {
            let m_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
                Vec2::new(415.0, 44.0),
            );
            if !paint_symbol(&painter, ui_atlas, "asset.game.missionInfoBG2Asset", m_rect, Color32::from_rgba_unmultiplied(255, 255, 255, 235)) {
                painter.rect_filled(m_rect, 6.0, Color32::from_rgba_unmultiplied(16, 24, 42, 200));
            }
            let text_pos = Pos2::new(m_rect.left() + 12.0, m_rect.center().y + 3.0);
            painter.text(
                text_pos + Vec2::new(1.0, 1.0),
                egui::Align2::LEFT_CENTER,
                banner,
                egui::FontId::proportional(11.5),
                Color32::from_rgba_unmultiplied(0, 0, 0, 210),
            );
            painter.text(
                text_pos,
                egui::Align2::LEFT_CENTER,
                banner,
                egui::FontId::proportional(11.5),
                Color32::from_rgb(255, 236, 150),
            );
        }

        // Fighters (paper-doll sprites + real tombstone for players, multi-frame SWF animations for PvE NPCs!)
        for f in self.fighters.values() {
            let pos = to_screen(f.x, f.y);
            let color = if !f.is_living {
                Color32::GRAY
            } else if f.is_npc {
                Color32::from_rgb(230, 130, 40)
            } else if f.team == 1 {
                Color32::from_rgb(70, 170, 255)
            } else {
                Color32::from_rgb(255, 95, 95)
            };

            if f.living_id == self.active_living_id && !self.game_over {
                painter.circle_stroke(pos, 26.0, Stroke::new(2.2_f32, Color32::YELLOW));
            }

            let mut drew_sprite = false;
            let mut sprite_top_offset = 24.0;
            if !f.is_npc {
                if !f.is_living {
                    let tomb_rect = Rect::from_min_size(
                        Pos2::new(pos.x - 22.0, pos.y - 42.0),
                        Vec2::new(44.0, 46.0),
                    );
                    if paint_symbol(&painter, ui_atlas, "asset.game.tombAsset", tomb_rect, Color32::WHITE) {
                        drew_sprite = true;
                        sprite_top_offset = 46.0;
                    }
                }
                if !drew_sprite {
                    if let Some(tex) = avatars.get_or_request(&f.style, f.sex, worker) {
                        let sprite_h = 56.0;
                        let sprite_w = sprite_h * (250.0 / 312.0);
                        let sprite_rect = Rect::from_min_size(
                            Pos2::new(pos.x - sprite_w * 0.5, pos.y - sprite_h + 6.0),
                            Vec2::new(sprite_w, sprite_h),
                        );
                        let sprite_uv = if f.direction >= 0 {
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0))
                        } else {
                            Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0))
                        };
                        let tint = if f.is_living {
                            Color32::WHITE
                        } else {
                            Color32::from_rgba_unmultiplied(150, 150, 150, 140)
                        };
                        painter.image(tex.id(), sprite_rect, sprite_uv, tint);
                        drew_sprite = true;
                        sprite_top_offset = 54.0;
                    }
                }
            } else if !f.model_id.is_empty() {
                let stem = f
                    .model_id
                    .rsplit('.')
                    .next()
                    .unwrap_or(&f.model_id)
                    .to_lowercase();
                let key = format!("npc:{stem}");
                anims.request_once(
                    &key,
                    format!("resource/image/game/living/{stem}.swf"),
                    format!("cache/living/{stem}.swf"),
                    false,
                    worker,
                );
                let anim_phase = battle_t + (f.living_id as f32 * 0.37);
                if let Some(tex) = anims.get_frame(&key, anim_phase, 6.0, true) {
                    let sz = tex.size_vec2();
                    let sprite_h = 54.0;
                    let aspect = if sz.y > 0.0 { sz.x / sz.y } else { 1.0 };
                    let sprite_w = (sprite_h * aspect).clamp(32.0, 96.0);
                    let sprite_rect = Rect::from_min_size(
                        Pos2::new(pos.x - sprite_w * 0.5, pos.y - sprite_h + 6.0),
                        Vec2::new(sprite_w, sprite_h),
                    );
                    let sprite_uv = if f.direction >= 0 {
                        Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0))
                    } else {
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0))
                    };
                    let tint = if f.is_living {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(140, 140, 140, 120)
                    };
                    painter.image(tex.id(), sprite_rect, sprite_uv, tint);
                    drew_sprite = true;
                    sprite_top_offset = 52.0;
                }
            }
            if !drew_sprite {
                painter.circle_filled(pos, if f.is_npc { 14.0 } else { 11.0 }, color);
            }

            // Aim vector for player
            if Some(f.living_id) == self.my_living_id && f.is_living {
                let rad = (self.aim_angle as f32).to_radians();
                let dir_f = f.direction as f32;
                let end = Pos2::new(pos.x + dir_f * rad.cos() * 38.0, pos.y - rad.sin() * 38.0);
                painter.line_segment([pos, end], Stroke::new(2.5_f32, Color32::WHITE));
            }

            // HP bar
            let hp_ratio = (f.blood.max(0) as f32 / f.max_blood.max(1) as f32).clamp(0.0, 1.0);
            let bar_w = 50.0;
            let bar_top = pos.y - sprite_top_offset;
            let bar_min = Pos2::new(pos.x - bar_w * 0.5, bar_top);
            painter.rect_filled(
                Rect::from_min_size(bar_min, Vec2::new(bar_w, 5.0)),
                1.0,
                Color32::from_rgb(60, 20, 20),
            );
            painter.rect_filled(
                Rect::from_min_size(bar_min, Vec2::new(bar_w * hp_ratio, 5.0)),
                1.0,
                if f.is_npc {
                    Color32::from_rgb(245, 110, 65)
                } else {
                    Color32::from_rgb(80, 225, 95)
                },
            );
            painter.text(
                Pos2::new(pos.x, bar_top - 10.0),
                egui::Align2::CENTER_CENTER,
                format!("{} ({})", f.nickname, f.blood),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
            if let Some((msg, _)) = self.speech_bubbles.get(&f.living_id) {
                let bubble_pos = Pos2::new(pos.x, bar_top - 26.0);
                let galley = painter.layout_no_wrap(
                    msg.clone(),
                    egui::FontId::proportional(11.0),
                    Color32::BLACK,
                );
                let pad = Vec2::new(6.0, 3.0);
                let bg_rect = Rect::from_center_size(bubble_pos, galley.size() + pad * 2.0);
                painter.rect_filled(
                    bg_rect,
                    4.0,
                    Color32::from_rgba_unmultiplied(255, 250, 220, 235),
                );
                painter.galley(bg_rect.min + pad, galley, Color32::BLACK);
            }
        }

        // Animated thrown projectiles (`skill/1.swf` + spark trail) & multi-frame SWF explosions (`bullet{id}.swf`)
        for s in &self.shots {
            let elapsed = now.duration_since(s.started_at).as_secs_f32();
            let sample_pos = |dt: f32| -> Pos2 {
                let t = (dt / s.duration_s).clamp(0.0, 1.0);
                if let Some((ix, iy)) = s.impact {
                    let px = s.start_x + (ix - s.start_x) * t;
                    let arc_lift = 4.0 * t * (1.0 - t) * (-s.vy.abs().min(300.0) * 0.45);
                    let py = s.start_y + (iy - s.start_y) * t + arc_lift;
                    to_screen(px, py)
                } else {
                    let px = s.start_x + s.vx * dt * 0.5;
                    let py = s.start_y + s.vy * dt * 0.5 + 180.0 * dt * dt;
                    to_screen(px, py)
                }
            };

            if elapsed <= s.duration_s {
                // Glowing particle trail behind thrown object
                for step in 1..=5 {
                    let prev_t = (elapsed - step as f32 * 0.035).max(0.0);
                    let p_pos = sample_pos(prev_t);
                    let alpha = (210 - step * 35).max(30) as u8;
                    let rad = (6.0 - step as f32 * 0.8).max(2.0);
                    painter.circle_filled(
                        p_pos,
                        rad,
                        Color32::from_rgba_unmultiplied(255, 200, 75, alpha),
                    );
                }
                let cur_pos = sample_pos(elapsed);
                if let Some(tex) = anims.get_frame("proj:default", elapsed, 14.0, true) {
                    let pr = Rect::from_center_size(cur_pos, Vec2::splat(34.0));
                    painter.image(tex.id(), pr, full_uv, Color32::WHITE);
                } else {
                    painter.circle_filled(
                        cur_pos,
                        7.0,
                        Color32::from_rgba_unmultiplied(255, 190, 60, 120),
                    );
                    painter.circle_filled(cur_pos, 4.5, Color32::from_rgb(255, 240, 140));
                }
            } else if let Some((ix, iy)) = s.impact {
                let blast_age = elapsed - s.duration_s;
                let center = to_screen(ix, iy);
                let mut drew_swf_blast = false;
                if let Some(bk) = &s.blast_key {
                    if let Some(tex) = anims.get_frame(bk, blast_age, 22.0, false) {
                        let size = (s.radii * scale_y * 2.6).clamp(72.0, 180.0);
                        let br = Rect::from_center_size(center, Vec2::splat(size));
                        painter.image(tex.id(), br, full_uv, Color32::WHITE);
                        drew_swf_blast = true;
                    }
                }
                if !drew_swf_blast {
                    let blast_t = (blast_age / 0.6).clamp(0.0, 1.0);
                    let r = (s.radii * scale_y * (0.4 + blast_t)).max(8.0);
                    painter.circle_filled(
                        center,
                        r * 0.65,
                        Color32::from_rgba_unmultiplied(
                            255,
                            160,
                            50,
                            ((1.0 - blast_t) * 150.0) as u8,
                        ),
                    );
                    painter.circle_stroke(
                        center,
                        r,
                        Stroke::new(2.5_f32, Color32::from_rgb(255, 140, 40)),
                    );
                }
            }
        }

        // POW / Stunt SWF Effect & Cut-in Banner
        if let Some(pt) = self.pow_fx_started_at {
            let age = now.duration_since(pt).as_secs_f32();
            if let Some(active) = self.fighters.get(&self.active_living_id) {
                let center = to_screen(active.x, active.y - 24.0);
                if let Some(tex) = anims.get_frame("pow:default", age, 16.0, false) {
                    let pr = Rect::from_center_size(center, Vec2::splat(135.0));
                    painter.image(tex.id(), pr, full_uv, Color32::WHITE);
                }
            }
            let banner_rect = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 58.0),
                Vec2::new(260.0, 38.0),
            );
            painter.rect_filled(
                banner_rect,
                8.0,
                Color32::from_rgba_unmultiplied(180, 45, 20, 220),
            );
            painter.rect_stroke(
                banner_rect,
                8.0,
                Stroke::new(2.0_f32, Color32::from_rgb(255, 226, 95)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                banner_rect.center(),
                egui::Align2::CENTER_CENTER,
                "★ TUYỆT CHIÊU POW! ★",
                egui::FontId::proportional(17.0),
                Color32::from_rgb(255, 240, 140),
            );
        }

        // Floating Damage Popups
        for pop in &self.popups {
            let age = now.duration_since(pop.started_at).as_secs_f32();
            let alpha = ((1.0 - age / 1.8).clamp(0.0, 1.0) * 255.0) as u8;
            let sp = to_screen(pop.x, pop.y - age * 36.0);
            let col = if pop.is_crit {
                Color32::from_rgba_unmultiplied(255, 226, 70, alpha)
            } else {
                Color32::from_rgba_unmultiplied(255, 95, 80, alpha)
            };
            painter.text(
                sp,
                egui::Align2::CENTER_CENTER,
                &pop.text,
                egui::FontId::proportional(if pop.is_crit { 18.0 } else { 14.0 }),
                col,
            );
        }

        // Top-right Minimap overlay (click/drag to pan camera!)
        let mini_size = Vec2::new(164.0, 74.0);
        let mini_rect = Rect::from_min_size(
            Pos2::new(rect.right() - mini_size.x - 8.0, rect.top() + 8.0),
            mini_size,
        );
        painter.rect_filled(
            mini_rect,
            4.0,
            Color32::from_rgba_unmultiplied(12, 20, 36, 200),
        );
        painter.rect_stroke(
            mini_rect,
            4.0,
            Stroke::new(1.2_f32, Color32::from_rgb(212, 161, 67)),
            egui::StrokeKind::Inside,
        );
        for f in self.fighters.values() {
            if !f.is_living {
                continue;
            }
            let mx = mini_rect.left() + (f.x / self.map_w.max(1.0)) * mini_rect.width();
            let my = mini_rect.top() + (f.y / self.map_h.max(1.0)) * mini_rect.height();
            let dot_col = if Some(f.living_id) == self.my_living_id {
                Color32::from_rgb(80, 240, 110)
            } else if f.is_npc {
                Color32::from_rgb(255, 130, 50)
            } else if f.team == 1 {
                Color32::from_rgb(80, 180, 255)
            } else {
                Color32::from_rgb(255, 90, 90)
            };
            painter.circle_filled(Pos2::new(mx, my), 3.0, dot_col);
        }
        let cam_box = Rect::from_min_max(
            Pos2::new(mini_rect.left() + u0 * mini_rect.width(), mini_rect.top() + 1.0),
            Pos2::new(mini_rect.left() + u1 * mini_rect.width(), mini_rect.bottom() - 1.0),
        );
        painter.rect_stroke(
            cam_box,
            2.0,
            Stroke::new(1.2_f32, Color32::WHITE),
            egui::StrokeKind::Inside,
        );
        let mini_resp =
            ui.interact(mini_rect, ui.id().with("minimap"), egui::Sense::click_and_drag());
        if (mini_resp.clicked() || mini_resp.dragged()) && max_cam_x > 0.0 {
            if let Some(pt) = mini_resp.interact_pointer_pos() {
                let frac = ((pt.x - mini_rect.left()) / mini_rect.width()).clamp(0.0, 1.0);
                self.cam_x = (frac * self.map_w - view_w_world * 0.5).clamp(0.0, max_cam_x);
                self.cam_manual_until = Some(now + Duration::from_secs(4));
            }
        }

        // Post-match Result & 9-Card Reward Flip Panel (`gameover.swf`)
        if self.game_over {
            ui.add_space(6.0);
            let my_res = self
                .my_living_id
                .and_then(|id| self.results.iter().find(|r| r.living_id == id));
            let is_win = my_res.is_some_and(|r| r.is_win);
            let banner = match my_res {
                Some(r) if r.is_win => "★ CHIẾN THẮNG! ★",
                Some(_) => "THẤT BẠI",
                None => "TRẬN ĐẤU KẾT THÚC",
            };
            ui.horizontal(|ui| {
                if is_win {
                    if let Some(tex) = ui_atlas.get("asset.experience.rightViewWin") {
                        ui.image((tex.id(), Vec2::new(48.0, 42.0)));
                    }
                }
                ui.heading(RichText::new(banner).color(Color32::from_rgb(255, 224, 110)));
                if let Some(r) = my_res {
                    ui.label(format!(
                        "| Hạ gục: {} | +{} GP | Công trạng: {} | Lượt lật thẻ: {}",
                        r.total_kill, r.gain_gp, r.gain_offer, r.can_take_out
                    ));
                }
            });

            ui.horizontal_wrapped(|ui| {
                for idx in 0u8..9 {
                    if let Some(card) = self.flipped_cards.get(&idx) {
                        let tpl = game_data.and_then(|d| d.items.get(&card.template_id));
                        let item_name = tpl.map(|i| i.name.as_str()).unwrap_or("Vật phẩm");
                        let tag = if card.is_auto { " (auto)" } else { "" };
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                if let Some(t) = tpl {
                                    if let Some(tex) = icons.get_or_request(
                                        t.template_id,
                                        t.category_id,
                                        &t.pic,
                                        true,
                                        worker,
                                    ) {
                                        ui.image((tex.id(), Vec2::new(24.0, 24.0)));
                                    }
                                }
                                ui.label(format!(
                                    "#{}: {} x{}{}",
                                    idx + 1,
                                    item_name,
                                    card.count,
                                    tag
                                ));
                            });
                        });
                    } else if ui.button(format!("🃏 Lật thẻ #{}", idx + 1)).clicked() {
                        worker.send(NetCommand::BattleTakeCard(idx));
                    }
                }
            });
            return return_to_room;
        }

        // Bottom Gunny Battle HUD powered by `game.swf` bitmaps!
        ui.add_space(4.0);
        if let Some(me) = self.my_living_id.and_then(|id| self.fighters.get(&id)).cloned() {
            if self.is_my_turn() {
                ctx.input(|inp| {
                    if inp.key_pressed(egui::Key::ArrowUp) || inp.key_pressed(egui::Key::W) {
                        self.aim_angle = (self.aim_angle + 2).min(90);
                    }
                    if inp.key_pressed(egui::Key::ArrowDown) || inp.key_pressed(egui::Key::S) {
                        self.aim_angle = (self.aim_angle - 2).max(0);
                    }
                    if inp.key_pressed(egui::Key::ArrowLeft) || inp.key_pressed(egui::Key::A) {
                        let nx = (me.x as i32 - 20).max(0);
                        worker.send(NetCommand::BattleDirection(-1));
                        worker.send(NetCommand::BattleMove {
                            x: nx,
                            y: me.y as i32,
                            dir: 255,
                            turn: self.turn_index as i16,
                        });
                    }
                    if inp.key_pressed(egui::Key::ArrowRight) || inp.key_pressed(egui::Key::D) {
                        let nx = (me.x as i32 + 20).min(self.map_w as i32);
                        worker.send(NetCommand::BattleDirection(1));
                        worker.send(NetCommand::BattleMove {
                            x: nx,
                            y: me.y as i32,
                            dir: 1,
                            turn: self.turn_index as i16,
                        });
                    }
                    if inp.key_pressed(egui::Key::F) {
                        worker.send(NetCommand::BattleFly);
                    }
                    if inp.key_pressed(egui::Key::P) {
                        worker.send(NetCommand::BattleSkip);
                    }
                    if inp.key_down(egui::Key::Space) {
                        if !self.charging {
                            self.charging = true;
                            self.aim_power = 0.0;
                        }
                        self.aim_power = (self.aim_power + 55.0 * inp.stable_dt).min(100.0);
                    } else if self.charging {
                        self.charging = false;
                        self.last_power = Some(self.aim_power);
                        let force = (self.aim_power * 20.0) as i32;
                        let angle = if me.direction >= 0 {
                            -self.aim_angle
                        } else {
                            -(180 - self.aim_angle)
                        };
                        worker.send(NetCommand::BattleFire {
                            x: me.x as i32,
                            y: me.y as i32,
                            force,
                            angle,
                        });
                    }
                });
            }

            egui::Frame::window(ui.style())
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        Self::draw_angle_wheel(ui, ui_atlas, self.aim_angle, me.direction);

                        // Real `asset.game.dander.bg` circular POW meter
                        let (d_rect, d_resp) =
                            ui.allocate_exact_size(Vec2::splat(64.0), egui::Sense::click());
                        let dp = ui.painter();
                        let dander_ratio = (me.dander as f32 / 200.0).clamp(0.0, 1.0);
                        let dander_tint = if me.dander >= 200 {
                            Color32::from_rgb(255, 230, 130)
                        } else {
                            Color32::WHITE
                        };
                        if !paint_symbol(dp, ui_atlas, "asset.game.dander.bg", d_rect, dander_tint)
                        {
                            dp.circle_filled(d_rect.center(), 28.0, Color32::from_rgb(40, 24, 24));
                        }
                        dp.text(
                            d_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            if me.dander >= 200 {
                                "POW!".into()
                            } else {
                                format!("{:.0}%", dander_ratio * 100.0)
                            },
                            egui::FontId::proportional(13.0),
                            if me.dander >= 200 {
                                Color32::from_rgb(255, 235, 110)
                            } else {
                                Color32::WHITE
                            },
                        );
                        if d_resp.clicked() && self.is_my_turn() && me.dander >= 200 {
                            self.pow_fx_started_at = Some(Instant::now());
                            worker.send(NetCommand::BattleStunt);
                        }

                        ui.vertical(|ui| {
                            // Top row: Real Energy strip + Quick Actions
                            ui.horizontal(|ui| {
                                let (e_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(118.0, 16.0),
                                    egui::Sense::hover(),
                                );
                                let ep = ui.painter();
                                paint_symbol(ep, ui_atlas, "asset.game.energy.back", e_rect, Color32::WHITE);
                                let er = (me.energy as f32 / 240.0).clamp(0.0, 1.0);
                                ep.rect_filled(
                                    Rect::from_min_size(
                                        e_rect.min + Vec2::new(2.0, 2.0),
                                        Vec2::new((e_rect.width() - 4.0) * er, e_rect.height() - 4.0),
                                    ),
                                    2.0,
                                    Color32::from_rgb(75, 200, 100),
                                );
                                ep.text(
                                    e_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("Thể lực {}/240", me.energy),
                                    egui::FontId::proportional(10.5),
                                    Color32::WHITE,
                                );

                                ui.separator();
                                let my_turn = self.is_my_turn();
                                if ui
                                    .add_enabled(my_turn, egui::Button::new("Bắn! (Space)"))
                                    .clicked()
                                {
                                    self.last_power = Some(self.aim_power);
                                    let force = (self.aim_power * 20.0) as i32;
                                    let angle = if me.direction >= 0 {
                                        -self.aim_angle
                                    } else {
                                        -(180 - self.aim_angle)
                                    };
                                    worker.send(NetCommand::BattleFire {
                                        x: me.x as i32,
                                        y: me.y as i32,
                                        force,
                                        angle,
                                    });
                                }
                                if ui
                                    .add_enabled(
                                        my_turn && me.dander >= 200,
                                        egui::Button::new("🔥 POW!"),
                                    )
                                    .clicked()
                                {
                                    self.pow_fx_started_at = Some(Instant::now());
                                    worker.send(NetCommand::BattleStunt);
                                }
                                if ui
                                    .add_enabled(my_turn, egui::Button::new("✈ Bay (F)"))
                                    .clicked()
                                {
                                    worker.send(NetCommand::BattleFly);
                                }
                                if ui
                                    .add_enabled(my_turn, egui::Button::new("⏭ Bỏ lượt (P)"))
                                    .clicked()
                                {
                                    worker.send(NetCommand::BattleSkip);
                                }
                            });

                            ui.add_space(4.0);
                            // Bottom row: Real `game.swf` Power Bar (`rulingGrayStripAsset` + `rulingLightStripAsset` + `rulingAsset` + `rulingBtnAsset`)
                            ui.horizontal(|ui| {
                                let bar_w = 460.0;
                                let bar_h = 22.0;
                                let (p_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(bar_w, bar_h),
                                    egui::Sense::hover(),
                                );
                                let bp = ui.painter();
                                let drew_gray = paint_symbol(
                                    bp,
                                    ui_atlas,
                                    "asset.game.rulingGrayStripAsset",
                                    p_rect,
                                    Color32::WHITE,
                                );
                                if !drew_gray {
                                    bp.rect_filled(p_rect, 4.0, Color32::from_rgb(16, 22, 36));
                                }

                                let frac = (self.aim_power / 100.0).clamp(0.0, 1.0);
                                let fill_rect = Rect::from_min_size(
                                    p_rect.min,
                                    Vec2::new(p_rect.width() * frac, p_rect.height()),
                                );
                                if let Some(light_tex) =
                                    ui_atlas.get("asset.game.rulingLightStripAsset")
                                {
                                    let clip_uv =
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(frac, 1.0));
                                    bp.image(light_tex.id(), fill_rect, clip_uv, Color32::WHITE);
                                } else {
                                    bp.rect_filled(
                                        fill_rect,
                                        4.0,
                                        if self.charging {
                                            Color32::from_rgb(245, 165, 40)
                                        } else {
                                            Color32::from_rgb(70, 175, 240)
                                        },
                                    );
                                }

                                // Ruler ticks overlay (`asset.game.rulingAsset`)
                                paint_symbol(bp, ui_atlas, "asset.game.rulingAsset", p_rect, Color32::WHITE);

                                // Previous-shot marker pin (`asset.game.rulingBtnAsset`)
                                if let Some(prev) = self.last_power {
                                    let px = p_rect.left()
                                        + (prev / 100.0).clamp(0.0, 1.0) * p_rect.width();
                                    let pin_rect = Rect::from_center_size(
                                        Pos2::new(px, p_rect.center().y),
                                        Vec2::new(16.0, 24.0),
                                    );
                                    if !paint_symbol(
                                        bp,
                                        ui_atlas,
                                        "asset.game.rulingBtnAsset",
                                        pin_rect,
                                        Color32::WHITE,
                                    ) {
                                        bp.line_segment(
                                            [
                                                Pos2::new(px, p_rect.top() - 2.0),
                                                Pos2::new(px, p_rect.bottom() + 2.0),
                                            ],
                                            Stroke::new(2.5_f32, Color32::from_rgb(255, 70, 70)),
                                        );
                                    }
                                }

                                let p_label = format!("Lực: {:.0} / 100  (Giữ Space nạp lực)", self.aim_power);
                                bp.text(
                                    p_rect.center() + Vec2::new(1.0, 1.0),
                                    egui::Align2::CENTER_CENTER,
                                    &p_label,
                                    egui::FontId::proportional(11.5),
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 220),
                                );
                                bp.text(
                                    p_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    p_label,
                                    egui::FontId::proportional(11.5),
                                    Color32::WHITE,
                                );

                                ui.small("Góc:");
                                ui.add(
                                    egui::DragValue::new(&mut self.aim_angle)
                                        .range(0..=90)
                                        .suffix("°"),
                                );
                                ui.small("Lực:");
                                ui.add(
                                    egui::DragValue::new(&mut self.aim_power)
                                        .range(1.0..=100.0)
                                        .speed(1.0),
                                );
                            });
                        });
                    });
                });
        }

        return_to_room
    }
}
