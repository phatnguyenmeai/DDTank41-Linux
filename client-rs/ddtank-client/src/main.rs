mod avatar;
mod battle;
mod config;
mod inventory;
mod social;
mod ui_assets;
mod worker;

use std::collections::VecDeque;

use ddtank_audio::AudioEngine;
use ddtank_data::GameData;
use ddtank_net::{HttpLoginInfo, ServerEntry, TransportMode};
use ddtank_proto::{BattleEvent, ChatMessage, LoginSummary, RoomEvent, RoomPlayer, RoomSummary};
use eframe::egui;

use crate::avatar::{AvatarCache, IconCache};
use crate::battle::BattleState;
use crate::config::{ClientConfig, SavedTransport};
use crate::inventory::InventoryState;
use crate::social::SocialState;
use crate::worker::{NetCommand, NetEvent, NetWorker, RgbaBitmap};

#[derive(Debug, PartialEq, Eq)]
enum AuthTab {
    Login,
    Register,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LobbyTab {
    Rooms,
    Bag,
    Shop,
    Forge,
    Mail,
    Quests,
}

#[derive(Debug, PartialEq, Eq)]
enum Screen {
    Auth,
    CreateCharacter,
    ServerSelect,
    Lobby,
    Room,
    Battle,
}

struct DdtankApp {
    cfg: ClientConfig,
    audio: AudioEngine,
    worker: NetWorker,
    screen: Screen,
    auth_tab: AuthTab,
    password: String,
    nickname: String,
    male: bool,
    old_player: bool,
    status: String,
    error: Option<String>,
    http_info: Option<HttpLoginInfo>,
    servers: Vec<ServerEntry>,
    active_transport: Option<(TransportMode, u16)>,
    player: Option<LoginSummary>,
    game_data: Option<GameData>,
    data_counts: Option<(usize, usize, usize)>,
    // M2: Room list, current room, and chat
    hall_type: i32,
    rooms: Vec<RoomSummary>,
    new_room_name: String,
    new_room_pass: String,
    current_room: Option<RoomSummary>,
    room_players: Vec<RoomPlayer>,
    room_states: Vec<u8>,
    is_ready: bool,
    bot_count: i32,
    pve_map_id: i32,
    pve_hard_level: u8,
    chat_input: String,
    chat_log: VecDeque<ChatMessage>,
    active_modal: Option<LobbyTab>,
    hall_bg_pending: Option<RgbaBitmap>,
    hall_bg_tex: Option<egui::TextureHandle>,
    inventory: InventoryState,
    social: SocialState,
    avatars: AvatarCache,
    icons: IconCache,
    battle: BattleState,
    packet_log: VecDeque<String>,
}

fn install_unicode_font(ctx: &egui::Context) {
    let candidates: &[&str] = &[
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "system_unicode".into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "system_unicode".into());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("system_unicode".into());
            ctx.set_fonts(fonts);
            break;
        }
    }
}

impl DdtankApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_unicode_font(&cc.egui_ctx);
        ui_assets::apply_gunny_theme(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let worker = NetWorker::spawn(move || ctx.request_repaint());
        let cfg = ClientConfig::load();
        let audio = AudioEngine::new(cfg.bgm_volume, cfg.sfx_volume, cfg.muted);
        let nickname = cfg.username.clone();
        let hall_bg_pending = std::fs::read("cache/ui/hall.swf")
            .ok()
            .and_then(|bytes| ui_assets::extract_hall_background(&bytes));
        Self {
            cfg,
            audio,
            worker,
            screen: Screen::Auth,
            auth_tab: AuthTab::Login,
            password: String::new(),
            nickname,
            male: true,
            old_player: true,
            status: "Nhập địa chỉ server và tài khoản để bắt đầu.".into(),
            error: None,
            http_info: None,
            servers: Vec::new(),
            active_transport: None,
            player: None,
            game_data: None,
            data_counts: None,
            hall_type: 1,
            rooms: Vec::new(),
            new_room_name: "Phòng Rust PvP".into(),
            new_room_pass: String::new(),
            current_room: None,
            room_players: Vec::new(),
            room_states: Vec::new(),
            is_ready: false,
            bot_count: 1,
            pve_map_id: 1,
            pve_hard_level: 0,
            chat_input: String::new(),
            chat_log: VecDeque::with_capacity(100),
            active_modal: None,
            hall_bg_pending,
            hall_bg_tex: None,
            inventory: InventoryState::default(),
            social: SocialState::default(),
            avatars: AvatarCache::default(),
            icons: IconCache::default(),
            battle: BattleState::default(),
            packet_log: VecDeque::with_capacity(200),
        }
    }

    fn push_log(&mut self, line: String) {
        if self.packet_log.len() >= 200 {
            self.packet_log.pop_front();
        }
        self.packet_log.push_back(line);
    }

    fn process_events(&mut self) {
        for evt in self.worker.poll() {
            match evt {
                NetEvent::Status(s) => {
                    self.status = s;
                    self.error = None;
                }
                NetEvent::Error(e) => {
                    self.error = Some(e);
                }
                NetEvent::Registered(msg) => {
                    self.status = msg;
                    self.error = None;
                    self.auth_tab = AuthTab::Login;
                }
                NetEvent::NeedCharacter => {
                    self.screen = Screen::CreateCharacter;
                    self.status = "Tài khoản chưa có nhân vật. Hãy tạo nhân vật mới.".into();
                    self.error = None;
                }
                NetEvent::ServerList { info, servers } => {
                    self.http_info = Some(info);
                    self.servers = servers;
                    self.screen = Screen::ServerSelect;
                    self.status = "Chọn máy chủ để vào game.".into();
                    self.error = None;
                }
                NetEvent::GameDataLoaded {
                    items,
                    maps,
                    balls,
                    data,
                } => {
                    self.data_counts = Some((items, maps, balls));
                    self.game_data = Some(data);
                    self.status = format!("Đã tải dữ liệu game: {items} vật phẩm, {maps} bản đồ, {balls} loại đạn.");
                }
                NetEvent::SfxBankLoaded(bytes) => {
                    let n = self.audio.load_sfx_swf(&bytes);
                    self.push_log(format!("Audio: đã nạp {n} hiệu ứng SFX từ audio.swf"));
                }
                NetEvent::BgmLoaded { track_id, bytes } => {
                    self.audio.play_bgm_flv(&track_id, &bytes);
                    self.push_log(format!("Audio: phát nhạc nền #{track_id}"));
                }
                NetEvent::AvatarLoaded { key, bitmap } => {
                    self.avatars.insert_bitmap(key, bitmap);
                }
                NetEvent::ItemIconLoaded {
                    template_id,
                    bitmap,
                } => {
                    self.icons.insert_bitmap(template_id, bitmap);
                }
                NetEvent::HallBgLoaded(bitmap) => {
                    self.hall_bg_pending = Some(bitmap);
                }
                NetEvent::Connected { mode, port } => {
                    self.active_transport = Some((mode, port));
                    self.screen = Screen::Lobby;
                    self.status = format!("Đã kết nối ({mode:?}, cổng {port}), đang chờ dữ liệu nhân vật...");
                }
                NetEvent::LoginSuccess(summary) => {
                    self.player = Some(summary);
                    self.status = "Đăng nhập máy chủ thành công!".into();
                }
                NetEvent::PrivateInfo(info) => {
                    if let Some(p) = self.player.as_mut() {
                        p.money = info.money;
                        p.gold = info.gold;
                        p.medal = info.medal;
                        p.score = info.score;
                    }
                }
                NetEvent::Inventory(upd) => {
                    self.inventory.apply_update(upd);
                }
                NetEvent::StrengthenResult { success } => {
                    let msg = if success {
                        "Cường hoá THÀNH CÔNG!".to_string()
                    } else {
                        "Cường hoá thất bại (đã cộng điểm kinh nghiệm cường hoá).".to_string()
                    };
                    self.inventory.last_strengthen_msg = msg.clone();
                    self.status = msg;
                }
                NetEvent::MailList(mails) => {
                    self.status = format!("Đã tải {} thư trong hòm thư.", mails.len());
                    self.social.mails = mails;
                }
                NetEvent::Quests(list) => {
                    self.social.apply_quests(list);
                }
                NetEvent::Room(room_evt) => match room_evt {
                    RoomEvent::RoomList { total, rooms } => {
                        self.rooms = rooms;
                        self.status = format!("Danh sách phòng: {} phòng.", total);
                    }
                    RoomEvent::Created(room) => {
                        self.status = format!("Đã vào phòng #{} '{}'.", room.room_id, room.name);
                        self.current_room = Some(room);
                        self.room_players.clear();
                        self.room_states.clear();
                        self.is_ready = false;
                        self.screen = Screen::Room;
                    }
                    RoomEvent::PlayerAdded(p) => {
                        self.room_players.retain(|x| x.player_id != p.player_id);
                        self.room_players.push(p);
                        self.room_players.sort_by_key(|x| x.slot);
                    }
                    RoomEvent::PlayerRemoved { player_id, .. } => {
                        let is_self = self
                            .http_info
                            .as_ref()
                            .is_some_and(|i| i.player_id == player_id);
                        if is_self {
                            self.current_room = None;
                            self.room_players.clear();
                            self.screen = Screen::Lobby;
                            self.worker.send(NetCommand::RefreshRoomList {
                                hall_type: self.hall_type,
                            });
                        } else {
                            self.room_players.retain(|x| x.player_id != player_id);
                        }
                    }
                    RoomEvent::PlayerStates(states) => {
                        self.room_states = states;
                    }
                    RoomEvent::Other(sub) => {
                        self.push_log(format!("<- GAME_ROOM sub={sub}"));
                    }
                },
                NetEvent::MapAssets {
                    map_id,
                    back,
                    fore,
                    dead,
                } => {
                    self.battle.set_map_assets(map_id, back, fore, dead);
                }
                NetEvent::Battle(evt) => {
                    match &evt {
                        BattleEvent::GameCreate { .. } => {
                            self.screen = Screen::Battle;
                        }
                        BattleEvent::GameLoad { map_id, .. } => {
                            self.screen = Screen::Battle;
                            if let Some(music) = self
                                .game_data
                                .as_ref()
                                .and_then(|d| d.maps.get(map_id))
                                .map(|m| m.back_music.trim())
                                .filter(|m| !m.is_empty())
                            {
                                if self.audio.current_bgm() != Some(music) {
                                    self.worker.send(NetCommand::LoadBgm(music.to_string()));
                                }
                            }
                        }
                        BattleEvent::Fire { bombs, .. } => {
                            if let Some(first) = bombs.first() {
                                if let Some(ball) = self
                                    .game_data
                                    .as_ref()
                                    .and_then(|d| d.balls.get(&first.ball_id))
                                {
                                    self.audio.play_sfx(&ball.shoot_sound);
                                    self.audio.play_sfx(&ball.bomb_sound);
                                } else {
                                    self.audio.play_sfx("114");
                                }
                            }
                        }
                        _ => {}
                    }
                    let my_id = self.http_info.as_ref().map(|i| i.player_id);
                    self.battle.apply_event(evt, my_id, self.game_data.as_ref());
                    if self.battle.game_over {
                        self.status = "Trận đấu kết thúc! Hãy lật thẻ nhận thưởng rồi quay lại phòng chờ.".into();
                    }
                }
                NetEvent::Chat(msg) => {
                    if self.chat_log.len() >= 100 {
                        self.chat_log.pop_front();
                    }
                    self.chat_log.push_back(msg);
                }
                NetEvent::PacketLog(line) => self.push_log(line),
                NetEvent::Disconnected(reason) => {
                    self.active_transport = None;
                    self.player = None;
                    self.current_room = None;
                    self.room_players.clear();
                    self.inventory.clear();
                    self.social.clear();
                    self.screen = if self.servers.is_empty() {
                        Screen::Auth
                    } else {
                        Screen::ServerSelect
                    };
                    self.status = reason;
                }
            }
        }
    }

    fn draw_backdrop(&self, ui: &mut egui::Ui, dim_alpha: u8) -> egui::Rect {
        let rect = ui.max_rect();
        let painter = ui.painter();
        if let Some(tex) = &self.hall_bg_tex {
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
            painter.image(tex.id(), rect, uv, egui::Color32::WHITE);
            if dim_alpha > 0 {
                painter.rect_filled(
                    rect,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(12, 18, 32, dim_alpha),
                );
            }
        } else {
            painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(20, 32, 54));
        }
        rect
    }

    fn ui_auth(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.draw_backdrop(ui, 145);
        egui::Area::new(egui::Id::new("auth_card"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(470.0);
                        ui.vertical_centered(|ui| {
                            ui.heading(
                                egui::RichText::new("GUNNY / DDTANK 4.1")
                                    .size(24.0)
                                    .color(egui::Color32::from_rgb(255, 222, 115)),
                            );
                            ui.small("Rust Native Client — Chạy mượt không cần Ruffle Flash");
                        });
                        ui.add_space(10.0);

                        egui::Grid::new("server_grid")
                            .num_columns(2)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Địa chỉ server:");
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.cfg.server_url)
                                            .desired_width(240.0)
                                            .hint_text("http://127.0.0.1:16200"),
                                    );
                                    egui::ComboBox::from_id_salt("saved_servers")
                                        .selected_text("Đã lưu")
                                        .show_ui(ui, |ui| {
                                            for s in &self.cfg.saved_servers {
                                                if ui
                                                    .selectable_label(self.cfg.server_url == *s, s)
                                                    .clicked()
                                                {
                                                    self.cfg.server_url = s.clone();
                                                }
                                            }
                                        });
                                });
                                ui.end_row();

                                ui.label("Kết nối socket:");
                                ui.horizontal(|ui| {
                                    ui.radio_value(
                                        &mut self.cfg.transport,
                                        SavedTransport::Auto,
                                        "Tự động",
                                    );
                                    ui.radio_value(
                                        &mut self.cfg.transport,
                                        SavedTransport::Tcp,
                                        "TCP",
                                    );
                                    ui.radio_value(
                                        &mut self.cfg.transport,
                                        SavedTransport::WebSocket,
                                        "WebSocket",
                                    );
                                });
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.auth_tab, AuthTab::Login, "Đăng nhập");
                            ui.selectable_value(
                                &mut self.auth_tab,
                                AuthTab::Register,
                                "Đăng ký nhanh",
                            );
                        });
                        ui.separator();

                        egui::Grid::new("auth_grid")
                            .num_columns(2)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Tài khoản:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.cfg.username)
                                        .desired_width(240.0),
                                );
                                ui.end_row();

                                ui.label("Mật khẩu:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.password)
                                        .password(true)
                                        .desired_width(240.0),
                                );
                                ui.end_row();
                            });

                        ui.add_space(12.0);
                        let btn_label = match self.auth_tab {
                            AuthTab::Login => "Đăng nhập vào Game",
                            AuthTab::Register => "Đăng ký ngay",
                        };
                        ui.vertical_centered(|ui| {
                            if ui
                                .add_sized(
                                    [200.0, 32.0],
                                    egui::Button::new(egui::RichText::new(btn_label).strong()),
                                )
                                .clicked()
                            {
                                let server_url = self.cfg.server_url.trim().to_string();
                                let username = self.cfg.username.trim().to_string();
                                let password = self.password.clone();
                                self.cfg.remember_server(&server_url);
                                self.nickname = username.clone();
                                match self.auth_tab {
                                    AuthTab::Login => self.worker.send(NetCommand::PortalLogin {
                                        server_url,
                                        username,
                                        password,
                                    }),
                                    AuthTab::Register => self.worker.send(NetCommand::Register {
                                        server_url,
                                        username,
                                        password,
                                    }),
                                }
                            }
                        });
                    });
            });
    }

    fn ui_create_character(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.draw_backdrop(ui, 145);
        egui::Area::new(egui::Id::new("create_char_card"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(450.0);
                        ui.heading(
                            egui::RichText::new("Tạo nhân vật mới")
                                .color(egui::Color32::from_rgb(255, 222, 115)),
                        );
                        ui.separator();
                        ui.horizontal(|ui| {
                            if let Some(tex) =
                                self.avatars.get_or_request("", self.male, &self.worker)
                            {
                                ui.image((tex.id(), egui::Vec2::new(72.0, 90.0)));
                            }
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Tên nhân vật:");
                                    ui.text_edit_singleline(&mut self.nickname);
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Giới tính:");
                                    ui.radio_value(&mut self.male, true, "Nam");
                                    ui.radio_value(&mut self.male, false, "Nữ");
                                });
                                ui.checkbox(&mut self.old_player, "Người chơi cũ (bỏ qua tân thủ)");
                            });
                        });
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button("Tạo nhân vật").clicked() {
                                self.worker.send(NetCommand::CreateCharacter {
                                    nickname: self.nickname.trim().to_string(),
                                    male: self.male,
                                    old_player: self.old_player,
                                });
                            }
                            if ui.button("Quay lại").clicked() {
                                self.screen = Screen::Auth;
                            }
                        });
                    });
            });
    }

    fn ui_server_select(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.draw_backdrop(ui, 125);
        egui::Area::new(egui::Id::new("server_select_card"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(520.0);
                        ui.horizontal(|ui| {
                            ui.heading(
                                egui::RichText::new("Chọn máy chủ")
                                    .color(egui::Color32::from_rgb(255, 222, 115)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Đổi tài khoản").clicked() {
                                        self.screen = Screen::Auth;
                                    }
                                },
                            );
                        });
                        if let Some(info) = &self.http_info {
                            ui.label(format!("Nhân vật: {} (ID {})", info.nickname, info.player_id));
                        }
                        if let Some((i, m, b)) = self.data_counts {
                            ui.small(format!(
                                "Dữ liệu game: {i} vật phẩm · {m} bản đồ · {b} loại đạn"
                            ));
                        }
                        ui.separator();

                        let mode: TransportMode = self.cfg.transport.into();
                        let servers = self.servers.clone();
                        ui.horizontal_wrapped(|ui| {
                            for s in servers {
                                ui.group(|ui| {
                                    ui.set_min_width(230.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.strong(
                                                egui::RichText::new(&s.name)
                                                    .size(15.0)
                                                    .color(egui::Color32::from_rgb(255, 232, 150)),
                                            );
                                            ui.small(format!(
                                                "Cổng {} · Online: {}",
                                                s.port, s.online
                                            ));
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.button("Vào game").clicked() {
                                                    self.worker.send(NetCommand::ConnectServer {
                                                        port: s.port,
                                                        mode,
                                                    });
                                                }
                                            },
                                        );
                                    });
                                });
                            }
                        });
                    });
            });
    }

    fn ui_chat_panel(&mut self, ui: &mut egui::Ui, channel: u8) {
        egui::ScrollArea::vertical()
            .id_salt(("chat_scroll", channel))
            .stick_to_bottom(true)
            .max_height(88.0)
            .show(ui, |ui| {
                for m in &self.chat_log {
                    ui.label(format!("[{}] {}: {}", m.channel, m.sender, m.text));
                }
            });
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.chat_input)
                    .desired_width(250.0)
                    .hint_text("Nhập tin nhắn..."),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("Gửi").clicked() || enter) && !self.chat_input.trim().is_empty() {
                let text = self.chat_input.trim().to_string();
                self.chat_input.clear();
                self.worker.send(NetCommand::SendChat { channel, text });
            }
        });
    }

    fn ui_rooms_modal_body(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Khu vực:");
            if ui.selectable_label(self.hall_type == 1, "⚔ Chiến đấu (PvP)").clicked() {
                self.hall_type = 1;
                self.worker.send(NetCommand::RefreshRoomList { hall_type: 1 });
            }
            if ui.selectable_label(self.hall_type == 2, "⛵ Viễn chinh (PvE)").clicked() {
                self.hall_type = 2;
                self.worker.send(NetCommand::RefreshRoomList { hall_type: 2 });
            }
            if ui.button("Làm mới").clicked() {
                self.worker.send(NetCommand::RefreshRoomList {
                    hall_type: self.hall_type,
                });
            }
        });

        ui.horizontal(|ui| {
            ui.label("Tên phòng:");
            ui.add(egui::TextEdit::singleline(&mut self.new_room_name).desired_width(165.0));
            ui.add(
                egui::TextEdit::singleline(&mut self.new_room_pass)
                    .desired_width(80.0)
                    .hint_text("Mật khẩu"),
            );
            if ui.button("Tạo phòng PvP").clicked() {
                self.worker.send(NetCommand::CreateRoom {
                    name: self.new_room_name.clone(),
                    password: self.new_room_pass.clone(),
                    room_type: 0,
                });
            }
            if ui.button("Tạo phòng PvE").clicked() {
                self.worker.send(NetCommand::CreateRoom {
                    name: self.new_room_name.clone(),
                    password: self.new_room_pass.clone(),
                    room_type: 4,
                });
            }
        });

        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("rooms_scroll")
            .max_height(210.0)
            .show(ui, |ui| {
                if self.rooms.is_empty() {
                    ui.label("Chưa có phòng nào. Hãy bấm 'Tạo phòng PvP', 'Tạo phòng PvE' hoặc 'Làm mới'.");
                } else {
                    let hall = self.hall_type;
                    let rooms = self.rooms.clone();
                    for r in rooms {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(format!("#{} {}", r.room_id, r.name));
                                ui.label(format!(
                                    "({}/{}) {}",
                                    r.player_count,
                                    r.places_count,
                                    if r.is_playing { "[Đang đấu]" } else { "[Đang chờ]" }
                                ));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if !r.is_playing && ui.button("Vào phòng").clicked() {
                                        self.worker.send(NetCommand::JoinRoom {
                                            hall_type: hall,
                                            room_id: r.room_id,
                                            password: String::new(),
                                        });
                                    }
                                });
                            });
                        });
                    }
                }
            });
    }

    fn ui_lobby(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = self.draw_backdrop(ui, 0);

        // Interactive building hotspots on the 1000x600 Gunny Quảng trường
        let buildings: &[(&str, (f32, f32, f32, f32), LobbyTab, Option<i32>)] = &[
            ("⚔ Phòng Game", (0.38, 0.21, 0.59, 0.62), LobbyTab::Rooms, Some(1)),
            ("⛵ Viễn Chinh", (0.73, 0.66, 0.99, 0.98), LobbyTab::Rooms, Some(2)),
            ("🛒 Cửa Hàng", (0.48, 0.62, 0.68, 0.96), LobbyTab::Shop, None),
            ("🔨 Tiệm Rèn", (0.64, 0.38, 0.78, 0.65), LobbyTab::Forge, None),
        ];

        let mut clicked_building: Option<(LobbyTab, Option<i32>)> = None;
        if self.active_modal.is_none() {
            for &(label, (x0, y0, x1, y1), tab, hall_opt) in buildings {
                let b_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(rect.left() + rect.width() * x0, rect.top() + rect.height() * y0),
                    egui::Pos2::new(rect.left() + rect.width() * x1, rect.top() + rect.height() * y1),
                );
                let resp = ui.interact(b_rect, ui.id().with(label), egui::Sense::click());
                let hovered = resp.hovered();
                let painter = ui.painter();
                if hovered {
                    painter.rect_filled(
                        b_rect,
                        10.0,
                        egui::Color32::from_rgba_unmultiplied(255, 225, 110, 48),
                    );
                    painter.rect_stroke(
                        b_rect,
                        10.0,
                        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(255, 225, 110)),
                        egui::StrokeKind::Inside,
                    );
                }
                // Crisp Gunny signboard pill at the top-center of each building
                let sign_center = egui::Pos2::new(b_rect.center().x, b_rect.top() + 14.0);
                let galley = painter.layout_no_wrap(
                    label.to_string(),
                    egui::FontId::proportional(if hovered { 14.0 } else { 12.5 }),
                    if hovered {
                        egui::Color32::from_rgb(255, 240, 150)
                    } else {
                        egui::Color32::WHITE
                    },
                );
                let pad = egui::Vec2::new(8.0, 3.0);
                let pill = egui::Rect::from_center_size(sign_center, galley.size() + pad * 2.0);
                painter.rect_filled(
                    pill,
                    6.0,
                    egui::Color32::from_rgba_unmultiplied(18, 28, 48, if hovered { 235 } else { 195 }),
                );
                painter.rect_stroke(
                    pill,
                    6.0,
                    egui::Stroke::new(
                        1.2_f32,
                        if hovered {
                            egui::Color32::from_rgb(255, 220, 100)
                        } else {
                            egui::Color32::from_rgb(212, 161, 67)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.galley(pill.min + pad, galley, egui::Color32::WHITE);

                if resp.clicked() {
                    clicked_building = Some((tab, hall_opt));
                }
            }
        }

        if let Some((tab, hall_opt)) = clicked_building {
            if let Some(ht) = hall_opt {
                self.hall_type = ht;
                self.worker.send(NetCommand::RefreshRoomList { hall_type: ht });
            }
            self.active_modal = Some(tab);
        }

        // Top-left Gunny Player HUD Badge
        egui::Area::new(egui::Id::new("hall_player_hud"))
            .fixed_pos(rect.min + egui::Vec2::new(10.0, 10.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(p) = &self.player {
                                if let Some(tex) = self.avatars.get_or_request(&p.style, p.sex, &self.worker) {
                                    ui.image((tex.id(), egui::Vec2::new(42.0, 52.0)));
                                }
                                ui.vertical(|ui| {
                                    let nick = self
                                        .http_info
                                        .as_ref()
                                        .map(|i| i.nickname.as_str())
                                        .unwrap_or("Gunner");
                                    ui.horizontal(|ui| {
                                        ui.strong(
                                            egui::RichText::new(nick)
                                                .size(14.0)
                                                .color(egui::Color32::from_rgb(255, 226, 120)),
                                        );
                                        ui.small(format!("LC: {} · VIP {}", p.fight_power, p.vip_level));
                                    });
                                    ui.small(format!("Vàng: {} · Xu: {}", p.gold, p.money));
                                    ui.small(format!(
                                        "Công/Thủ/Nhanh/May: {}/{}/{}/{}",
                                        p.attack, p.defence, p.agility, p.luck
                                    ));
                                });
                            } else {
                                ui.label("Đang tải nhân vật...");
                            }
                            if ui.small_button("Thoát").clicked() {
                                self.worker.send(NetCommand::Disconnect);
                            }
                        });
                    });
            });

        // Bottom-left Compact Chat Overlay
        egui::Area::new(egui::Id::new("hall_chat_hud"))
            .fixed_pos(egui::Pos2::new(rect.left() + 10.0, rect.bottom() - 134.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .fill(egui::Color32::from_rgba_unmultiplied(16, 24, 42, 205))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(310.0);
                        self.ui_chat_panel(ui, 5);
                    });
            });

        // Bottom-right Quick Action Dock
        egui::Area::new(egui::Id::new("hall_dock_hud"))
            .fixed_pos(egui::Pos2::new(rect.right() - 385.0, rect.bottom() - 48.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("🎒 Túi đồ").clicked() {
                                self.active_modal = Some(LobbyTab::Bag);
                            }
                            if ui.button("✉ Hòm thư").clicked() {
                                self.worker.send(NetCommand::RefreshMail);
                                self.active_modal = Some(LobbyTab::Mail);
                            }
                            if ui.button("📜 Nhiệm vụ").clicked() {
                                self.active_modal = Some(LobbyTab::Quests);
                            }
                            if ui.button("⚔ PvP").clicked() {
                                self.hall_type = 1;
                                self.worker.send(NetCommand::RefreshRoomList { hall_type: 1 });
                                self.active_modal = Some(LobbyTab::Rooms);
                            }
                            if ui.button("⛵ PvE").clicked() {
                                self.hall_type = 2;
                                self.worker.send(NetCommand::RefreshRoomList { hall_type: 2 });
                                self.active_modal = Some(LobbyTab::Rooms);
                            }
                        });
                    });
            });

        // Centered Gunny Modal Overlay when a building or dock icon is opened
        if let Some(tab) = self.active_modal {
            let title = match tab {
                LobbyTab::Rooms => {
                    if self.hall_type == 2 {
                        "⛵ Bến Tàu Viễn Chinh (PvE)"
                    } else {
                        "⚔ Phòng Game (PvP)"
                    }
                }
                LobbyTab::Bag => "🎒 Túi đồ & Trang bị",
                LobbyTab::Shop => "🛒 Cửa hàng Gunny",
                LobbyTab::Forge => "🔨 Tiệm Rèn",
                LobbyTab::Mail => "✉ Hòm thư",
                LobbyTab::Quests => "📜 Nhiệm vụ",
            };
            let mut open = true;
            let male = self.player.as_ref().map(|p| p.sex).unwrap_or(self.male);
            egui::Window::new(title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .fixed_size(egui::Vec2::new(680.0, 380.0))
                .show(ctx, |ui| match tab {
                    LobbyTab::Rooms => self.ui_rooms_modal_body(ui),
                    LobbyTab::Bag => self.inventory.ui_bag(
                        ui,
                        &self.worker,
                        self.game_data.as_ref(),
                        &mut self.icons,
                        male,
                    ),
                    LobbyTab::Shop => self.inventory.ui_shop(
                        ui,
                        &self.worker,
                        self.game_data.as_ref(),
                        &mut self.icons,
                        male,
                    ),
                    LobbyTab::Forge => self.inventory.ui_forge(
                        ui,
                        &self.worker,
                        self.game_data.as_ref(),
                        &mut self.icons,
                        male,
                    ),
                    LobbyTab::Mail => self.social.ui_mail(ui, &self.worker),
                    LobbyTab::Quests => {
                        self.social.ui_quests(ui, &self.worker, self.game_data.as_ref())
                    }
                });
            if !open {
                self.active_modal = None;
            }
        }
    }

    fn ui_room(&mut self, ui: &mut egui::Ui) {
        let is_pve = self.current_room.as_ref().is_some_and(|r| r.room_type == 4);
        ui.horizontal(|ui| {
            if let Some(r) = &self.current_room {
                let tag = if is_pve { " [PvE]" } else { " [PvP]" };
                ui.heading(format!("Phòng #{}{} — {}", r.room_id, tag, r.name));
            } else {
                ui.heading("Phòng chờ");
            }
            if ui.button("Rời phòng").clicked() {
                self.worker.send(NetCommand::LeaveRoom);
            }
        });
        ui.separator();

        if is_pve {
            const DUNGEONS: &[(i32, &str)] = &[
                (1, "Kiến Ma"),
                (2, "Gà Rừng"),
                (3, "Bộ Lạc Tà Thần"),
                (4, "Pháo Đài Hắc Ám"),
                (5, "Hang Rồng"),
                (7, "Đấu Trường Dũng Sĩ"),
            ];
            const DIFFS: &[(u8, &str)] = &[
                (0, "Dễ"),
                (1, "Thường"),
                (2, "Khó"),
                (3, "Anh Hùng"),
            ];
            let cur_dungeon = DUNGEONS
                .iter()
                .find(|(id, _)| *id == self.pve_map_id)
                .map(|(_, n)| *n)
                .unwrap_or("Khác");
            let cur_diff = DIFFS
                .iter()
                .find(|(id, _)| *id == self.pve_hard_level)
                .map(|(_, n)| *n)
                .unwrap_or("Dễ");
            ui.horizontal(|ui| {
                ui.strong("Phó bản:");
                egui::ComboBox::from_id_salt("pve_dungeon")
                    .selected_text(cur_dungeon)
                    .show_ui(ui, |ui| {
                        for &(id, name) in DUNGEONS {
                            ui.selectable_value(&mut self.pve_map_id, id, name);
                        }
                    });
                ui.strong("Độ khó:");
                egui::ComboBox::from_id_salt("pve_diff")
                    .selected_text(cur_diff)
                    .show_ui(ui, |ui| {
                        for &(id, name) in DIFFS {
                            ui.selectable_value(&mut self.pve_hard_level, id, name);
                        }
                    });
                if ui.button("Áp dụng").clicked() {
                    let room_name = self
                        .current_room
                        .as_ref()
                        .map(|r| r.name.clone())
                        .unwrap_or_else(|| self.new_room_name.clone());
                    self.worker.send(NetCommand::SetupRoom {
                        map_id: self.pve_map_id,
                        room_type: 4,
                        name: room_name,
                        password: self.new_room_pass.clone(),
                        hard_level: self.pve_hard_level,
                    });
                }
            });
            ui.separator();
        }

        ui.strong("Người chơi trong phòng:");
        let players_snapshot = self.room_players.clone();
        ui.horizontal_wrapped(|ui| {
            for p in &players_snapshot {
                let st = self.room_states.get(p.slot as usize).copied().unwrap_or(0);
                let st_text = match st {
                    2 => "Chủ phòng",
                    1 => "Sẵn sàng",
                    _ => "Chưa sẵn sàng",
                };
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        if let Some(tex) = self.avatars.get_or_request(&p.style, p.sex, &self.worker) {
                            ui.image((tex.id(), egui::Vec2::new(48.0, 60.0)));
                        }
                        ui.vertical(|ui| {
                            ui.strong(format!("{} (Lv.{})", p.nickname, p.grade));
                            ui.label(format!("Ô {} · Đội {} · {}", p.slot + 1, p.team, st_text));
                            ui.small(format!("VIP {} · Vũ khí #{}", p.vip_level, p.weapon_template_id));
                        });
                    });
                });
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ready_label = if self.is_ready { "Huỷ sẵn sàng" } else { "Sẵn sàng" };
            if ui.button(ready_label).clicked() {
                self.is_ready = !self.is_ready;
                self.worker.send(NetCommand::SetReady(self.is_ready));
            }
            if is_pve {
                if ui.button("Bắt đầu phó bản (Chủ phòng)").clicked() {
                    self.worker.send(NetCommand::StartGame { bot_count: 0 });
                }
            } else {
                ui.label("Bot:");
                ui.add(egui::DragValue::new(&mut self.bot_count).range(0..=4));
                if ui.button("Bắt đầu (Chủ phòng)").clicked() {
                    self.worker.send(NetCommand::StartGame {
                        bot_count: self.bot_count,
                    });
                }
            }
        });

        ui.separator();
        self.ui_chat_panel(ui, 3);
    }
}

impl eframe::App for DdtankApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events();
        self.avatars.sync(ctx);
        self.icons.sync(ctx);
        if let Some(bmp) = self.hall_bg_pending.take() {
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [bmp.width as usize, bmp.height as usize],
                &bmp.pixels,
            );
            self.hall_bg_tex = Some(ctx.load_texture("hall_bg", ci, egui::TextureOptions::LINEAR));
        }

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(err) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(230, 80, 80), format!("Lỗi: {err}"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut changed = false;
                    let mute_label = if self.audio.muted { "🔇" } else { "🔊" };
                    if ui.small_button(mute_label).clicked() {
                        self.audio.muted = !self.audio.muted;
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut self.audio.sfx_volume, 0.0..=1.0)
                                .show_value(false)
                                .text("SFX"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut self.audio.bgm_volume, 0.0..=1.0)
                                .show_value(false)
                                .text("BGM"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if changed {
                        self.audio.apply_volumes();
                        self.cfg.bgm_volume = self.audio.bgm_volume;
                        self.cfg.sfx_volume = self.audio.sfx_volume;
                        self.cfg.muted = self.audio.muted;
                        self.cfg.save();
                    }
                });
            });
        });

        let panel_frame = if matches!(
            self.screen,
            Screen::Auth | Screen::CreateCharacter | Screen::ServerSelect | Screen::Lobby
        ) {
            egui::Frame::NONE
        } else {
            egui::Frame::central_panel(&ctx.style())
        };
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| match self.screen {
                Screen::Auth => self.ui_auth(ui, ctx),
                Screen::CreateCharacter => self.ui_create_character(ui, ctx),
                Screen::ServerSelect => self.ui_server_select(ui, ctx),
                Screen::Lobby => self.ui_lobby(ui, ctx),
                Screen::Room => self.ui_room(ui),
                Screen::Battle => {
                    if self.battle.ui(
                        ui,
                        ctx,
                        &self.worker,
                        self.game_data.as_ref(),
                        &mut self.avatars,
                        &mut self.icons,
                    ) {
                        self.screen = Screen::Room;
                        if self.audio.current_bgm() != Some("062") {
                            self.worker.send(NetCommand::LoadBgm("062".into()));
                        }
                    }
                }
            });
    }
}

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ddtank_client=info,ddtank_net=info".into()),
        )
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DDTank 4.1 — Rust Client")
            .with_inner_size([960.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DDTank 4.1 — Rust Client",
        options,
        Box::new(|cc| Ok(Box::new(DdtankApp::new(cc)))),
    )
}
