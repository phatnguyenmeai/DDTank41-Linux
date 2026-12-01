use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use ddtank_data::GameData;
use ddtank_proto::{bomb_action, BattleEvent};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

use crate::worker::{NetCommand, NetWorker};

#[derive(Debug, Clone)]
pub struct Fighter {
    pub living_id: i32,
    #[allow(dead_code)]
    pub player_id: i32,
    pub nickname: String,
    pub team: i32,
    pub x: f32,
    pub y: f32,
    pub direction: i32,
    pub blood: i32,
    pub max_blood: i32,
    pub energy: i32,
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
}

pub struct BattleState {
    pub map_id: i32,
    pub map_name: String,
    pub map_w: f32,
    pub map_h: f32,
    pub wind: f32,
    pub turn_index: i32,
    pub active_living_id: i32,
    pub my_living_id: Option<i32>,
    pub fighters: HashMap<i32, Fighter>,
    pub craters: Vec<(f32, f32, f32)>,
    shots: Vec<ShotVisual>,
    pub aim_angle: i32,
    pub aim_power: f32,
    charging: bool,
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
            active_living_id: -1,
            my_living_id: None,
            fighters: HashMap::new(),
            craters: Vec::new(),
            shots: Vec::new(),
            aim_angle: 45,
            aim_power: 50.0,
            charging: false,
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
        self.my_living_id.is_some_and(|id| id == self.active_living_id)
    }

    pub fn apply_event(
        &mut self,
        evt: BattleEvent,
        my_player_id: Option<i32>,
        game_data: Option<&GameData>,
    ) -> bool {
        let mut game_over = false;
        match evt {
            BattleEvent::GameCreate { players, .. } => {
                self.fighters.clear();
                self.craters.clear();
                self.shots.clear();
                self.my_living_id = None;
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
                            team: p.team,
                            x: 400.0,
                            y: 400.0,
                            direction: if p.team == 1 { 1 } else { -1 },
                            blood: p.max_blood,
                            max_blood: p.max_blood.max(1),
                            energy: 240,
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
                    if m.foreground_width > 0 {
                        self.map_w = m.foreground_width as f32;
                    }
                    if m.foreground_height > 0 {
                        self.map_h = m.foreground_height as f32;
                    }
                } else {
                    self.map_name = format!("Map #{map_id}");
                }
                self.push_log(format!("Đang tải {} ({}x{}) — đã báo 100%.", self.map_name, self.map_w, self.map_h));
            }
            BattleEvent::LoadProgress { progress, player_id, .. } => {
                self.push_log(format!("Người chơi #{player_id} tải {progress}%"));
            }
            BattleEvent::StartGame { fighters } => {
                for f in fighters {
                    let entry = self.fighters.entry(f.living_id).or_insert_with(|| Fighter {
                        living_id: f.living_id,
                        player_id: f.living_id,
                        nickname: format!("Fighter #{}", f.living_id),
                        team: f.team,
                        x: f.x as f32,
                        y: f.y as f32,
                        direction: f.direction,
                        blood: f.blood,
                        max_blood: f.max_blood.max(1),
                        energy: 240,
                        is_living: true,
                    });
                    entry.x = f.x as f32;
                    entry.y = f.y as f32;
                    entry.direction = if f.direction >= 0 { 1 } else { -1 };
                    entry.blood = f.blood;
                    entry.max_blood = f.max_blood.max(1);
                    entry.team = f.team;
                }
                self.push_log("Trận đấu bắt đầu!".into());
            }
            BattleEvent::NextTurn {
                active_living_id,
                wind,
                turn_index,
                players,
                ..
            } => {
                self.active_living_id = active_living_id;
                self.wind = wind;
                self.turn_index = turn_index;
                self.charging = false;
                for p in players {
                    if let Some(f) = self.fighters.get_mut(&p.living_id) {
                        f.is_living = p.is_living;
                        f.x = p.x as f32;
                        f.y = p.y as f32;
                        f.blood = p.blood;
                        f.energy = p.energy;
                    }
                }
                let who = self
                    .fighters
                    .get(&active_living_id)
                    .map(|f| f.nickname.clone())
                    .unwrap_or_else(|| format!("#{active_living_id}"));
                self.push_log(format!("Lượt #{turn_index}: {who} (Gió {wind:+.1})"));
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
                    let mut impact = None;
                    let mut max_ms = 800;
                    for act in &b.actions {
                        max_ms = max_ms.max(act.time_ms);
                        match act.kind {
                            bomb_action::BOMB => {
                                impact = Some((act.p1 as f32, act.p2 as f32));
                                if b.dig_map {
                                    self.craters.push((
                                        act.p1 as f32,
                                        act.p2 as f32,
                                        (b.radii.max(20)) as f32,
                                    ));
                                }
                            }
                            bomb_action::KILL_PLAYER => {
                                let target_id = act.p1;
                                let dmg = act.p2;
                                let crit = act.p3 != 0;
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
            BattleEvent::GameOver => {
                self.push_log("Trận đấu kết thúc!".into());
                game_over = true;
            }
            BattleEvent::Other(_) => {}
        }
        game_over
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, worker: &NetWorker) {
        let now = Instant::now();
        self.shots.retain(|s| now.duration_since(s.started_at).as_secs_f32() < s.duration_s + 0.5);
        if !self.shots.is_empty() || self.charging {
            ctx.request_repaint();
        }

        // Top HUD
        ui.horizontal(|ui| {
            ui.heading(format!("Trận đấu — {}", self.map_name));
            ui.separator();
            ui.strong(format!("Gió: {:+.1}", self.wind));
            ui.separator();
            ui.label(format!("Lượt #{}", self.turn_index));
            if self.is_my_turn() {
                ui.colored_label(Color32::from_rgb(80, 230, 110), "● LƯỢT CỦA BẠN");
            } else {
                ui.label("Đang chờ lượt đối thủ...");
            }
        });

        // 2D Battle Canvas
        let avail = Vec2::new(ui.available_width(), 340.0);
        let (rect, _resp) = ui.allocate_exact_size(avail, egui::Sense::hover());
        let painter = ui.painter_at(rect);

        // Sky background
        painter.rect_filled(rect, 4.0, Color32::from_rgb(24, 34, 52));
        let scale_x = rect.width() / self.map_w.max(1.0);
        let scale_y = rect.height() / self.map_h.max(1.0);
        let to_screen = |wx: f32, wy: f32| -> Pos2 {
            Pos2::new(rect.left() + wx * scale_x, rect.top() + wy * scale_y)
        };

        // Ground line (reference)
        let ground_y = rect.bottom() - rect.height() * 0.22;
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), ground_y), rect.max),
            0.0,
            Color32::from_rgb(48, 62, 54),
        );

        // Craters from bomb impacts
        for &(cx, cy, cr) in &self.craters {
            painter.circle_filled(
                to_screen(cx, cy),
                (cr * scale_x).max(4.0),
                Color32::from_rgb(24, 34, 52),
            );
        }

        // Fighters
        for f in self.fighters.values() {
            let pos = to_screen(f.x, f.y);
            let color = if !f.is_living {
                Color32::GRAY
            } else if f.team == 1 {
                Color32::from_rgb(70, 170, 255)
            } else {
                Color32::from_rgb(255, 95, 95)
            };

            if f.living_id == self.active_living_id {
                painter.circle_stroke(pos, 16.0, Stroke::new(2.0_f32, Color32::YELLOW));
            }
            painter.circle_filled(pos, 10.0, color);

            // Aim vector for self
            if Some(f.living_id) == self.my_living_id && f.is_living {
                let rad = (self.aim_angle as f32).to_radians();
                let dir_f = f.direction as f32;
                let end = Pos2::new(pos.x + dir_f * rad.cos() * 28.0, pos.y - rad.sin() * 28.0);
                painter.line_segment([pos, end], Stroke::new(2.5_f32, Color32::WHITE));
            }

            // HP bar
            let hp_ratio = (f.blood.max(0) as f32 / f.max_blood.max(1) as f32).clamp(0.0, 1.0);
            let bar_w = 40.0;
            let bar_min = Pos2::new(pos.x - bar_w * 0.5, pos.y - 24.0);
            painter.rect_filled(
                Rect::from_min_size(bar_min, Vec2::new(bar_w, 5.0)),
                1.0,
                Color32::from_rgb(60, 20, 20),
            );
            painter.rect_filled(
                Rect::from_min_size(bar_min, Vec2::new(bar_w * hp_ratio, 5.0)),
                1.0,
                Color32::from_rgb(80, 220, 90),
            );
            painter.text(
                Pos2::new(pos.x, pos.y - 34.0),
                egui::Align2::CENTER_CENTER,
                format!("{} ({})", f.nickname, f.blood),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
        }

        // Animated shots & explosions
        for s in &self.shots {
            let elapsed = now.duration_since(s.started_at).as_secs_f32();
            let t = (elapsed / s.duration_s).clamp(0.0, 1.0);
            let cur_pos = if let Some((ix, iy)) = s.impact {
                // Smooth ballistic arc from start to server impact point
                let px = s.start_x + (ix - s.start_x) * t;
                let arc_lift = 4.0 * t * (1.0 - t) * (-s.vy.abs().min(300.0) * 0.45);
                let py = s.start_y + (iy - s.start_y) * t + arc_lift;
                to_screen(px, py)
            } else {
                let px = s.start_x + s.vx * elapsed * 0.5;
                let py = s.start_y + s.vy * elapsed * 0.5 + 180.0 * elapsed * elapsed;
                to_screen(px, py)
            };

            if elapsed <= s.duration_s {
                painter.circle_filled(cur_pos, 5.0, Color32::from_rgb(255, 220, 80));
            } else if let Some((ix, iy)) = s.impact {
                let blast_t = (elapsed - s.duration_s) / 0.5;
                painter.circle_stroke(
                    to_screen(ix, iy),
                    (s.radii * scale_x * (0.4 + blast_t)).max(6.0),
                    Stroke::new(2.5_f32, Color32::from_rgb(255, 140, 40)),
                );
            }
        }

        // Controls (keyboard + HUD)
        ui.add_space(6.0);
        let my_turn = self.is_my_turn();
        if my_turn {
            if let Some(me) = self.my_living_id.and_then(|id| self.fighters.get(&id)).cloned() {
                // Keyboard controls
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
                            dir: 255, // -1 as u8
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
                    if inp.key_down(egui::Key::Space) {
                        if !self.charging {
                            self.charging = true;
                            self.aim_power = 0.0;
                        }
                        self.aim_power = (self.aim_power + 55.0 * inp.stable_dt).min(100.0);
                    } else if self.charging {
                        self.charging = false;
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

                ui.horizontal(|ui| {
                    ui.label("Góc:");
                    ui.add(egui::Slider::new(&mut self.aim_angle, 0..=90).suffix("°"));
                    ui.label("Lực:");
                    ui.add(egui::Slider::new(&mut self.aim_power, 1.0..=100.0));
                    if ui.button("Bắn! (Space)").clicked() {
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
                    if ui.button("Bỏ lượt").clicked() {
                        worker.send(NetCommand::BattleSkip);
                    }
                });
            }
        } else {
            ui.label("Phím điều khiển khi tới lượt: A/D di chuyển · W/S chỉnh góc · Giữ Space nạp lực & thả để bắn.");
        }

        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("battle_log_scroll")
            .stick_to_bottom(true)
            .max_height(100.0)
            .show(ui, |ui| {
                for line in &self.log {
                    ui.monospace(line);
                }
            });
    }
}
