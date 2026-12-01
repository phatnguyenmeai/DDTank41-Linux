mod avatar;
mod battle;
mod config;
mod inventory;
mod social;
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
use crate::worker::{NetCommand, NetEvent, NetWorker};

#[derive(Debug, PartialEq, Eq)]
enum AuthTab {
    Login,
    Register,
}

#[derive(Debug, PartialEq, Eq)]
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
    search_query: String,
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
    lobby_tab: LobbyTab,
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
        let ctx = cc.egui_ctx.clone();
        let worker = NetWorker::spawn(move || ctx.request_repaint());
        let cfg = ClientConfig::load();
        let audio = AudioEngine::new(cfg.bgm_volume, cfg.sfx_volume, cfg.muted);
        let nickname = cfg.username.clone();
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
            search_query: String::new(),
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
            lobby_tab: LobbyTab::Rooms,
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

    fn ui_auth(&mut self, ui: &mut egui::Ui) {
        ui.heading("DDTank 4.1 — Rust Native Client (M1)");
        ui.add_space(8.0);

        egui::Grid::new("server_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Địa chỉ server:");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cfg.server_url)
                            .desired_width(280.0)
                            .hint_text("http://127.0.0.1:16200"),
                    );
                    egui::ComboBox::from_id_salt("saved_servers")
                        .selected_text("Đã lưu")
                        .show_ui(ui, |ui| {
                            for s in &self.cfg.saved_servers {
                                if ui.selectable_label(self.cfg.server_url == *s, s).clicked() {
                                    self.cfg.server_url = s.clone();
                                }
                            }
                        });
                });
                ui.end_row();

                ui.label("Kết nối socket:");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.cfg.transport, SavedTransport::Auto, "Tự động (TCP → WS)");
                    ui.radio_value(&mut self.cfg.transport, SavedTransport::Tcp, "TCP trực tiếp");
                    ui.radio_value(&mut self.cfg.transport, SavedTransport::WebSocket, "WebSocket");
                });
                ui.end_row();
            });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.auth_tab, AuthTab::Login, "Đăng nhập");
            ui.selectable_value(&mut self.auth_tab, AuthTab::Register, "Đăng ký nhanh");
        });
        ui.separator();

        egui::Grid::new("auth_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Tài khoản:");
                ui.add(egui::TextEdit::singleline(&mut self.cfg.username).desired_width(240.0));
                ui.end_row();

                ui.label("Mật khẩu:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .desired_width(240.0),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        let btn_label = match self.auth_tab {
            AuthTab::Login => "Đăng nhập",
            AuthTab::Register => "Đăng ký ngay",
        };
        if ui.button(btn_label).clicked() {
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
    }

    fn ui_create_character(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tạo nhân vật mới");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Tên nhân vật:");
            ui.text_edit_singleline(&mut self.nickname);
        });
        ui.horizontal(|ui| {
            ui.label("Giới tính:");
            ui.radio_value(&mut self.male, true, "Nam");
            ui.radio_value(&mut self.male, false, "Nữ");
        });
        ui.checkbox(&mut self.old_player, "Người chơi cũ (bỏ qua nhiệm vụ tân thủ)");
        ui.add_space(8.0);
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
    }

    fn ui_server_select(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Chọn máy chủ");
            if ui.button("Đổi tài khoản").clicked() {
                self.screen = Screen::Auth;
            }
        });
        if let Some(info) = &self.http_info {
            ui.label(format!("Nhân vật: {} (ID {})", info.nickname, info.player_id));
        }
        if let Some((i, m, b)) = self.data_counts {
            ui.label(format!("Dữ liệu game: {i} vật phẩm · {m} bản đồ · {b} loại đạn"));
        }
        ui.separator();

        let mode: TransportMode = self.cfg.transport.into();
        let servers = self.servers.clone();
        for s in servers {
            ui.horizontal(|ui| {
                ui.strong(&s.name);
                ui.label(format!("(cổng {}, online: {})", s.port, s.online));
                if ui.button("Vào game").clicked() {
                    self.worker.send(NetCommand::ConnectServer {
                        port: s.port,
                        mode,
                    });
                }
            });
        }
    }

    fn ui_chat_panel(&mut self, ui: &mut egui::Ui, channel: u8) {
        ui.label("Trò chuyện:");
        egui::ScrollArea::vertical()
            .id_salt("chat_scroll")
            .stick_to_bottom(true)
            .max_height(110.0)
            .show(ui, |ui| {
                for m in &self.chat_log {
                    ui.label(format!("[{}] {}: {}", m.channel, m.sender, m.text));
                }
            });
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.chat_input)
                    .desired_width(360.0)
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

    fn ui_lobby(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Sảnh Game (M4)");
            if let Some((mode, port)) = self.active_transport {
                ui.label(format!("| Kết nối: {mode:?} :{port}"));
            }
            if ui.button("Ngắt kết nối").clicked() {
                self.worker.send(NetCommand::Disconnect);
            }
        });

        if let Some(p) = &self.player {
            ui.horizontal(|ui| {
                if let Some(tex) = self.avatars.get_or_request(&p.style, p.sex, &self.worker) {
                    ui.image((tex.id(), egui::Vec2::new(40.0, 50.0)));
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("Lực chiến: {}", p.fight_power));
                        ui.label(format!("| Vàng: {}", p.gold));
                        ui.label(format!("| Xu: {}", p.money));
                        ui.label(format!("| VIP: {}", p.vip_level));
                    });
                    ui.label(format!(
                        "Công/Thủ/Nhanh/May: {}/{}/{}/{}",
                        p.attack, p.defence, p.agility, p.luck
                    ));
                });
            });
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.lobby_tab, LobbyTab::Rooms, "⚔ Sảnh & Phòng");
            ui.selectable_value(&mut self.lobby_tab, LobbyTab::Bag, "🎒 Túi đồ & Trang bị");
            ui.selectable_value(&mut self.lobby_tab, LobbyTab::Shop, "🛒 Cửa hàng");
            ui.selectable_value(&mut self.lobby_tab, LobbyTab::Forge, "🔨 Tiệm Rèn");
            if ui
                .selectable_value(&mut self.lobby_tab, LobbyTab::Mail, "✉ Hòm thư")
                .clicked()
            {
                self.worker.send(NetCommand::RefreshMail);
            }
            ui.selectable_value(&mut self.lobby_tab, LobbyTab::Quests, "📜 Nhiệm vụ");
        });
        ui.separator();

        let male = self.player.as_ref().map(|p| p.sex).unwrap_or(self.male);
        match self.lobby_tab {
            LobbyTab::Bag => {
                self.inventory
                    .ui_bag(ui, &self.worker, self.game_data.as_ref(), &mut self.icons, male);
                return;
            }
            LobbyTab::Shop => {
                self.inventory
                    .ui_shop(ui, &self.worker, self.game_data.as_ref(), &mut self.icons, male);
                return;
            }
            LobbyTab::Forge => {
                self.inventory
                    .ui_forge(ui, &self.worker, self.game_data.as_ref(), &mut self.icons, male);
                return;
            }
            LobbyTab::Mail => {
                self.social.ui_mail(ui, &self.worker);
                return;
            }
            LobbyTab::Quests => {
                self.social
                    .ui_quests(ui, &self.worker, self.game_data.as_ref());
                return;
            }
            LobbyTab::Rooms => {}
        }

        ui.horizontal(|ui| {
            ui.strong("Danh sách phòng:");
            if ui.selectable_label(self.hall_type == 1, "Chiến đấu (PvP)").clicked() {
                self.hall_type = 1;
                self.worker.send(NetCommand::RefreshRoomList { hall_type: 1 });
            }
            if ui.selectable_label(self.hall_type == 2, "Viễn chinh (PvE)").clicked() {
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
            ui.label("Tạo phòng:");
            ui.add(egui::TextEdit::singleline(&mut self.new_room_name).desired_width(180.0));
            ui.add(
                egui::TextEdit::singleline(&mut self.new_room_pass)
                    .desired_width(90.0)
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

        egui::ScrollArea::vertical()
            .id_salt("rooms_scroll")
            .max_height(150.0)
            .show(ui, |ui| {
                if self.rooms.is_empty() {
                    ui.label("Chưa có phòng nào. Hãy bấm 'Tạo phòng PvP', 'Tạo phòng PvE' hoặc 'Làm mới'.");
                } else {
                    let hall = self.hall_type;
                    let rooms = self.rooms.clone();
                    for r in rooms {
                        ui.horizontal(|ui| {
                            ui.strong(format!("#{} {}", r.room_id, r.name));
                            ui.label(format!(
                                "({}/{}) {}",
                                r.player_count,
                                r.places_count,
                                if r.is_playing { "[Đang đấu]" } else { "[Đang chờ]" }
                            ));
                            if !r.is_playing && ui.button("Vào phòng").clicked() {
                                self.worker.send(NetCommand::JoinRoom {
                                    hall_type: hall,
                                    room_id: r.room_id,
                                    password: String::new(),
                                });
                            }
                        });
                    }
                }
            });

        ui.separator();
        self.ui_chat_panel(ui, 5);

        ui.add_space(6.0);
        if let Some(data) = &self.game_data {
            ui.collapsing(
                format!("Tra cứu XML ({} vật phẩm, {} map)", data.items.len(), data.maps.len()),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Tìm:");
                        ui.text_edit_singleline(&mut self.search_query);
                    });
                    let q = self.search_query.to_lowercase();
                    egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                        let mut shown = 0;
                        for item in data.items.values() {
                            if q.is_empty() || item.name.to_lowercase().contains(&q) {
                                ui.label(format!(
                                    "[{}] {} (ATK {} DEF {} AGI {} LUK {})",
                                    item.template_id, item.name, item.attack, item.defence, item.agility, item.luck
                                ));
                                shown += 1;
                                if shown >= 30 {
                                    break;
                                }
                            }
                        }
                    });
                },
            );
        }

        ui.collapsing("Nhật ký gói tin", |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(130.0)
                .show(ui, |ui| {
                    for line in &self.packet_log {
                        ui.monospace(line);
                    }
                });
        });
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

        egui::CentralPanel::default().show(ctx, |ui| match self.screen {
            Screen::Auth => self.ui_auth(ui),
            Screen::CreateCharacter => self.ui_create_character(ui),
            Screen::ServerSelect => self.ui_server_select(ui),
            Screen::Lobby => self.ui_lobby(ui),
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
