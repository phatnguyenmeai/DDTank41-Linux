use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use ddtank_data::GameData;
use ddtank_net::{
    GameConnection, GameSession, HttpLoginInfo, MailEntry, PortalClient, ServerEntry, TransportMode,
};
use ddtank_proto::{
    build_buy_goods, build_change_item_place, build_game_direction, build_game_fire,
    build_game_fly, build_game_load_progress, build_game_mission_start, build_game_move,
    build_game_skip, build_game_stunt, build_game_take_card, build_item_strengthen,
    build_mail_delete, build_mail_get_attach, build_quest_finish, build_room_create,
    build_room_join, build_room_leave, build_room_list_request, build_room_ready,
    build_room_setup_change, build_room_start, build_scene_chat, code, code_name,
    parse_battle_event, parse_grid_goods, parse_login_response, parse_private_info,
    parse_quest_update, parse_room_event, parse_scene_chat, BattleEvent, ChatMessage,
    InventoryUpdate, LoginSummary, PackageOut, PrivateInfoUpdate, QuestProgress, RoomEvent,
};
use tokio::sync::mpsc as tokio_mpsc;

/// Decoded RGBA image buffer for map background / destructible foreground.
#[derive(Debug, Clone)]
pub struct RgbaBitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Commands sent from the UI thread to the background network thread.
#[derive(Debug)]
pub enum NetCommand {
    Register {
        server_url: String,
        username: String,
        password: String,
    },
    PortalLogin {
        server_url: String,
        username: String,
        password: String,
    },
    CreateCharacter {
        nickname: String,
        male: bool,
        old_player: bool,
    },
    ConnectServer {
        port: u16,
        mode: TransportMode,
    },
    RefreshRoomList {
        hall_type: i32,
    },
    CreateRoom {
        name: String,
        password: String,
        room_type: u8,
    },
    SetupRoom {
        map_id: i32,
        room_type: u8,
        name: String,
        password: String,
        hard_level: u8,
    },
    JoinRoom {
        hall_type: i32,
        room_id: i32,
        password: String,
    },
    LeaveRoom,
    SetReady(bool),
    StartGame {
        bot_count: i32,
    },
    SendChat {
        channel: u8,
        text: String,
    },
    MoveItem {
        bag: u8,
        place: i32,
        to_bag: u8,
        to_place: i32,
        count: i32,
    },
    BuyGoods {
        goods_id: i32,
        buy_option: i32,
        dress: bool,
    },
    StrengthenItem {
        is_consortia: bool,
    },
    RefreshMail,
    ClaimMail {
        mail_id: i32,
    },
    DeleteMail {
        mail_id: i32,
    },
    FinishQuest {
        quest_id: i32,
    },
    LoadBgm(String),
    LoadAvatar {
        key: String,
        style: String,
        male: bool,
    },
    LoadItemIcon {
        template_id: i32,
        category_id: i32,
        pic: String,
        male: bool,
    },
    LoadMapThumb(i32),
    LoadCombatAnim {
        key: String,
        rel_path: String,
        cache_path: String,
        slice_sheet: bool,
    },
    LoadCrater(String),
    BattleDirection(i32),
    BattleMove {
        x: i32,
        y: i32,
        dir: u8,
        turn: i16,
    },
    BattleFire {
        x: i32,
        y: i32,
        force: i32,
        angle: i32,
    },
    BattleSkip,
    BattleStunt,
    BattleFly,
    BattleTakeCard(u8),
    Disconnect,
}

/// Events sent from the background network thread back to the UI thread.
#[derive(Debug)]
pub enum NetEvent {
    Status(String),
    Error(String),
    Registered(String),
    NeedCharacter,
    ServerList {
        info: HttpLoginInfo,
        servers: Vec<ServerEntry>,
    },
    GameDataLoaded {
        items: usize,
        maps: usize,
        balls: usize,
        data: GameData,
    },
    SfxBankLoaded(Vec<u8>),
    BgmLoaded {
        track_id: String,
        bytes: Vec<u8>,
    },
    AvatarLoaded {
        key: String,
        bitmap: RgbaBitmap,
    },
    ItemIconLoaded {
        template_id: i32,
        bitmap: RgbaBitmap,
    },
    MapThumbLoaded {
        map_id: i32,
        bitmap: RgbaBitmap,
    },
    UiAtlasLoaded(std::collections::HashMap<String, RgbaBitmap>),
    CombatAnimLoaded {
        key: String,
        frames: Vec<RgbaBitmap>,
    },
    CraterLoaded {
        crater_id: String,
        crater: RgbaBitmap,
        brink: Option<RgbaBitmap>,
    },
    HallBgLoaded(RgbaBitmap),
    MapAssets {
        map_id: i32,
        back: Option<RgbaBitmap>,
        fore: Option<RgbaBitmap>,
        dead: Option<RgbaBitmap>,
    },
    Connected {
        mode: TransportMode,
        port: u16,
    },
    LoginSuccess(LoginSummary),
    PrivateInfo(PrivateInfoUpdate),
    Inventory(InventoryUpdate),
    StrengthenResult {
        success: bool,
    },
    MailList(Vec<MailEntry>),
    Quests(Vec<QuestProgress>),
    Room(RoomEvent),
    Battle(BattleEvent),
    Chat(ChatMessage),
    PacketLog(String),
    Disconnected(String),
}

#[derive(Clone)]
struct EventSender {
    tx: mpsc::Sender<NetEvent>,
    repaint: std::sync::Arc<dyn Fn() + Send + Sync + 'static>,
}

impl EventSender {
    fn send(&self, evt: NetEvent) {
        let _ = self.tx.send(evt);
        (self.repaint)();
    }
}

pub struct NetWorker {
    cmd_tx: tokio_mpsc::UnboundedSender<NetCommand>,
    evt_rx: Receiver<NetEvent>,
}

impl NetWorker {
    pub fn spawn(repaint: impl Fn() + Send + Sync + 'static) -> Self {
        let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<NetCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<NetEvent>();

        thread::Builder::new()
            .name("ddtank-net-worker".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime");

                rt.block_on(async move {
                    let ev = EventSender {
                        tx: evt_tx,
                        repaint: std::sync::Arc::new(repaint),
                    };
                    let send = |evt: NetEvent| ev.send(evt);

                    let mut portal: Option<PortalClient> = None;
                    let mut session: Option<GameSession> = None;
                    let mut http_info: Option<HttpLoginInfo> = None;
                    let mut conn: Option<GameConnection> = None;

                    loop {
                        if let Some(active_conn) = conn.as_mut() {
                            tokio::select! {
                                cmd = cmd_rx.recv() => {
                                    match cmd {
                                        Some(NetCommand::Disconnect) | None => {
                                            conn = None;
                                            send(NetEvent::Disconnected("Đã ngắt kết nối.".into()));
                                            if cmd.is_none() { break; }
                                        }
                                        Some(NetCommand::RefreshRoomList { hall_type }) => {
                                            let pkt = build_room_list_request(hall_type, 10000);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::CreateRoom { name, password, room_type }) => {
                                            let pkt = build_room_create(room_type, 2, &name, &password);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::SetupRoom { map_id, room_type, name, password, hard_level }) => {
                                            let pkt = build_room_setup_change(map_id, room_type, &name, &password, 2, hard_level);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::JoinRoom { hall_type, room_id, password }) => {
                                            let pkt = build_room_join(hall_type, room_id, &password);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::LeaveRoom) => {
                                            if let Err(e) = active_conn.send_packet(&build_room_leave()).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::SetReady(ready)) => {
                                            if let Err(e) = active_conn.send_packet(&build_room_ready(ready)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::StartGame { bot_count }) => {
                                            if let Err(e) = active_conn.send_packet(&build_room_start(bot_count)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::SendChat { channel, text }) => {
                                            let nick = http_info.as_ref().map(|i| i.nickname.as_str()).unwrap_or("");
                                            let pkt = build_scene_chat(channel, false, nick, &text);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::MoveItem { bag, place, to_bag, to_place, count }) => {
                                            let pkt = build_change_item_place(bag, place, to_bag, to_place, count, false);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BuyGoods { goods_id, buy_option, dress }) => {
                                            let pkt = build_buy_goods(goods_id, buy_option, dress);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::StrengthenItem { is_consortia }) => {
                                            let pkt = build_item_strengthen(is_consortia);
                                            if let Err(e) = active_conn.send_packet(&pkt).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::RefreshMail) => {
                                            if let (Some(p_ref), Some(info)) = (portal.as_ref(), http_info.as_ref()) {
                                                match p_ref.load_user_mail(info.player_id).await {
                                                    Ok(mails) => send(NetEvent::MailList(mails)),
                                                    Err(e) => send(NetEvent::Error(format!("Lỗi tải thư: {e}"))),
                                                }
                                            }
                                        }
                                        Some(NetCommand::ClaimMail { mail_id }) => {
                                            if let Err(e) = active_conn.send_packet(&build_mail_get_attach(mail_id, 0)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            } else if let (Some(p_ref), Some(info)) = (portal.as_ref(), http_info.as_ref()) {
                                                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                                                if let Ok(mails) = p_ref.load_user_mail(info.player_id).await {
                                                    send(NetEvent::MailList(mails));
                                                }
                                            }
                                        }
                                        Some(NetCommand::DeleteMail { mail_id }) => {
                                            if let Err(e) = active_conn.send_packet(&build_mail_delete(mail_id)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            } else if let (Some(p_ref), Some(info)) = (portal.as_ref(), http_info.as_ref()) {
                                                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                                                if let Ok(mails) = p_ref.load_user_mail(info.player_id).await {
                                                    send(NetEvent::MailList(mails));
                                                }
                                            }
                                        }
                                        Some(NetCommand::FinishQuest { quest_id }) => {
                                            if let Err(e) = active_conn.send_packet(&build_quest_finish(quest_id, 0)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::LoadBgm(track_id)) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                if let Some(bytes) = fetch_cached_bytes(
                                                    p_ref.base_url(),
                                                    &format!("resource/sound/{track_id}.flv"),
                                                    &PathBuf::from(format!("cache/sound/{track_id}.flv")),
                                                )
                                                .await
                                                {
                                                    send(NetEvent::BgmLoaded { track_id, bytes });
                                                }
                                            }
                                        }
                                        Some(NetCommand::LoadAvatar { key, style, male }) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                if let Some(bitmap) =
                                                    fetch_composite_avatar(p_ref.base_url(), &style, male).await
                                                {
                                                    send(NetEvent::AvatarLoaded { key, bitmap });
                                                }
                                            }
                                        }
                                        Some(NetCommand::LoadItemIcon {
                                            template_id,
                                            category_id,
                                            pic,
                                            male,
                                        }) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                if let Some(bitmap) = fetch_item_icon(
                                                    p_ref.base_url(),
                                                    category_id,
                                                    &pic,
                                                    male,
                                                )
                                                .await
                                                {
                                                    send(NetEvent::ItemIconLoaded {
                                                        template_id,
                                                        bitmap,
                                                    });
                                                }
                                            }
                                        }
                                        Some(NetCommand::LoadMapThumb(map_id)) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                let http = reqwest::Client::new();
                                                let rel = format!("resource/image/map/{map_id}/samll_map.png");
                                                let cache = PathBuf::from(format!("cache/maps/{map_id}/samll_map.png"));
                                                if let Some(bitmap) =
                                                    fetch_cached_image(&http, p_ref.base_url(), &rel, &cache).await
                                                {
                                                    send(NetEvent::MapThumbLoaded { map_id, bitmap });
                                                }
                                            }
                                        }
                                        Some(NetCommand::LoadCombatAnim {
                                            key,
                                            rel_path,
                                            cache_path,
                                            slice_sheet,
                                        }) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                let base = p_ref.base_url().clone();
                                                let ev_bg = ev.clone();
                                                tokio::spawn(async move {
                                                    if let Some(swf_bytes) = fetch_cached_bytes(
                                                        &base,
                                                        &rel_path,
                                                        &PathBuf::from(&cache_path),
                                                    )
                                                    .await
                                                    {
                                                        let frames = crate::ui_assets::extract_swf_frames(
                                                            &swf_bytes,
                                                            24,
                                                            18,
                                                            slice_sheet,
                                                        );
                                                        if !frames.is_empty() {
                                                            ev_bg.send(NetEvent::CombatAnimLoaded {
                                                                key,
                                                                frames,
                                                            });
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                        Some(NetCommand::LoadCrater(crater_id)) => {
                                            if let Some(p_ref) = portal.as_ref() {
                                                let base = p_ref.base_url().clone();
                                                let ev_bg = ev.clone();
                                                tokio::spawn(async move {
                                                    let http = reqwest::Client::new();
                                                    let c_rel = format!("resource/image/bomb/crater/{crater_id}/crater.png");
                                                    let b_rel = format!("resource/image/bomb/crater/{crater_id}/craterbrink.png");
                                                    let c_cache = PathBuf::from(format!("cache/crater/{crater_id}_crater.png"));
                                                    let b_cache = PathBuf::from(format!("cache/crater/{crater_id}_brink.png"));
                                                    let (crater, brink) = tokio::join!(
                                                        fetch_cached_image(&http, &base, &c_rel, &c_cache),
                                                        fetch_cached_image(&http, &base, &b_rel, &b_cache),
                                                    );
                                                    if let Some(crater) = crater {
                                                        ev_bg.send(NetEvent::CraterLoaded {
                                                            crater_id,
                                                            crater,
                                                            brink,
                                                        });
                                                    }
                                                });
                                            }
                                        }
                                        Some(NetCommand::BattleDirection(dir)) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_direction(dir)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleMove { x, y, dir, turn }) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_move(x, y, dir, turn)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleFire { x, y, force, angle }) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_fire(x, y, force, angle)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleSkip) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_skip()).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleStunt) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_stunt()).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleFly) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_fly()).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(NetCommand::BattleTakeCard(idx)) => {
                                            if let Err(e) = active_conn.send_packet(&build_game_take_card(idx)).await {
                                                send(NetEvent::Error(e.to_string()));
                                            }
                                        }
                                        Some(other) => {
                                            conn = None;
                                            handle_command(other, &mut portal, &mut session, &mut http_info, &mut conn, &ev).await;
                                        }
                                    }
                                }
                                pkt = active_conn.recv_packet() => {
                                    match pkt {
                                        Ok(Some(mut p)) => {
                                            let name = code_name(p.code);
                                            match p.code {
                                                code::LOGIN => match parse_login_response(&mut p) {
                                                    Ok(Ok(summary)) => {
                                                        send(NetEvent::LoginSuccess(summary));
                                                    }
                                                    Ok(Err(msg)) => send(NetEvent::Error(format!("Đăng nhập thất bại: {msg}"))),
                                                    Err(e) => send(NetEvent::PacketLog(format!("LOGIN parse err: {e}"))),
                                                },
                                                code::UPDATE_PRIVATE_INFO => match parse_private_info(&mut p) {
                                                    Ok(info) => send(NetEvent::PrivateInfo(info)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("PRIVATE_INFO parse err: {e}"))),
                                                },
                                                code::GRID_GOODS => match parse_grid_goods(&mut p) {
                                                    Ok(inv) => send(NetEvent::Inventory(inv)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("GRID_GOODS parse err: {e}"))),
                                                },
                                                code::ITEM_STRENGTHEN => {
                                                    let res = p.read_u8().unwrap_or(1);
                                                    send(NetEvent::StrengthenResult { success: res == 0 });
                                                }
                                                code::QUEST_UPDATE => match parse_quest_update(&mut p) {
                                                    Ok(list) => send(NetEvent::Quests(list)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("QUEST_UPDATE parse err: {e}"))),
                                                },
                                                code::MAIL_RESPONSE => {
                                                    if let (Some(p_ref), Some(info)) = (portal.as_ref(), http_info.as_ref()) {
                                                        if let Ok(mails) = p_ref.load_user_mail(info.player_id).await {
                                                            send(NetEvent::MailList(mails));
                                                        }
                                                    }
                                                }
                                                code::GAME_ROOM_LIST => {
                                                    let _ = active_conn.send_packet(&build_room_list_request(1, 10000)).await;
                                                }
                                                code::GAME_ROOM => match parse_room_event(&mut p) {
                                                    Ok(evt) => send(NetEvent::Room(evt)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("GAME_ROOM parse err: {e}"))),
                                                },
                                                code::GAME_CMD => match parse_battle_event(&mut p) {
                                                    Ok(evt) => {
                                                        if let BattleEvent::GameLoad { map_id, .. } = evt {
                                                            let load_start = std::time::Instant::now();
                                                            if let Some(p_ref) = portal.as_ref() {
                                                                let (back, fore, dead) = fetch_map_bitmaps(p_ref, map_id).await;
                                                                send(NetEvent::MapAssets { map_id, back, fore, dead });
                                                            }
                                                            let elapsed = load_start.elapsed();
                                                            if elapsed < std::time::Duration::from_millis(250) {
                                                                tokio::time::sleep(std::time::Duration::from_millis(250) - elapsed).await;
                                                            }
                                                            let _ = active_conn
                                                                .send_packet(&build_game_load_progress(100))
                                                                .await;
                                                        }
                                                        if matches!(evt, BattleEvent::MissionPrepare) {
                                                            let _ = active_conn
                                                                .send_packet(&build_game_mission_start())
                                                                .await;
                                                        }
                                                        send(NetEvent::Battle(evt));
                                                    }
                                                    Err(e) => send(NetEvent::PacketLog(format!("GAME_CMD parse err: {e}"))),
                                                },
                                                code::SCENE_CHAT => match parse_scene_chat(&mut p) {
                                                    Ok(msg) => send(NetEvent::Chat(msg)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("SCENE_CHAT parse err: {e}"))),
                                                },
                                                code::PING => {
                                                    let _ = active_conn.send_packet(&PackageOut::new(code::PING)).await;
                                                    send(NetEvent::PacketLog("<- PING / -> PING".into()));
                                                }
                                                code::KIT_USER => {
                                                    let reason = p.read_utf().unwrap_or_default();
                                                    conn = None;
                                                    send(NetEvent::Disconnected(format!("Bị ngắt kết nối: {reason}")));
                                                }
                                                code::SYS_MESSAGE => {
                                                    let _ = p.read_i32();
                                                    let msg = p.read_utf().unwrap_or_default();
                                                    send(NetEvent::PacketLog(format!("[Hệ thống] {msg}")));
                                                }
                                                _ => {
                                                    send(NetEvent::PacketLog(format!(
                                                        "<- {name} (code={}, len={})", p.code, p.length
                                                    )));
                                                }
                                            }
                                        }
                                        Ok(None) => {
                                            conn = None;
                                            send(NetEvent::Disconnected("Server đã đóng kết nối.".into()));
                                        }
                                        Err(e) => {
                                            conn = None;
                                            send(NetEvent::Disconnected(format!("Lỗi kết nối: {e}")));
                                        }
                                    }
                                }
                            }
                        } else {
                            let Some(cmd) = cmd_rx.recv().await else {
                                break;
                            };
                            handle_command(cmd, &mut portal, &mut session, &mut http_info, &mut conn, &ev).await;
                        }
                    }
                });
            })
            .expect("spawn net worker");

        Self { cmd_tx, evt_rx }
    }

    pub fn send(&self, cmd: NetCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn poll(&self) -> Vec<NetEvent> {
        let mut out = Vec::new();
        while let Ok(evt) = self.evt_rx.try_recv() {
            out.push(evt);
        }
        out
    }
}

async fn handle_command(
    cmd: NetCommand,
    portal: &mut Option<PortalClient>,
    session: &mut Option<GameSession>,
    http_info: &mut Option<HttpLoginInfo>,
    conn: &mut Option<GameConnection>,
    ev: &EventSender,
) {
    let send = |evt: NetEvent| ev.send(evt);
    match cmd {
        NetCommand::Register {
            server_url,
            username,
            password,
        } => {
            send(NetEvent::Status("Đang đăng ký tài khoản...".into()));
            let p = match PortalClient::new(&server_url) {
                Ok(p) => p,
                Err(e) => return send(NetEvent::Error(e.to_string())),
            };
            match p.register(&username, &password).await {
                Ok(true) => send(NetEvent::Registered(format!(
                    "Đăng ký '{username}' thành công! Bạn có thể đăng nhập ngay."
                ))),
                Ok(false) => send(NetEvent::Error(format!("Tài khoản '{username}' đã tồn tại."))),
                Err(e) => send(NetEvent::Error(e.to_string())),
            }
        }
        NetCommand::PortalLogin {
            server_url,
            username,
            password,
        } => {
            send(NetEvent::Status("Đang xác thực với server...".into()));
            let p = match PortalClient::new(&server_url) {
                Ok(p) => p,
                Err(e) => return send(NetEvent::Error(e.to_string())),
            };
            let sess = match p.login(&username, &password).await {
                Ok(s) => s,
                Err(e) => return send(NetEvent::Error(e.to_string())),
            };
            let road_key = sess.key.clone();
            let info_opt = match p.request_login(&sess, &road_key, &username).await {
                Ok(i) => i,
                Err(e) => return send(NetEvent::Error(e.to_string())),
            };
            *portal = Some(p.clone());
            *session = Some(sess);

            match info_opt {
                Some(info) if !info.is_first && info.player_id > 0 && !info.nickname.is_empty() => {
                    *http_info = Some(info.clone());
                    fetch_servers_and_data(&p, info, ev).await;
                }
                _ => {
                    send(NetEvent::NeedCharacter);
                }
            }
        }
        NetCommand::CreateCharacter {
            nickname,
            male,
            old_player,
        } => {
            let (Some(p), Some(sess)) = (portal.as_ref(), session.as_ref()) else {
                return send(NetEvent::Error("Chưa đăng nhập portal.".into()));
            };
            send(NetEvent::Status(format!("Đang tạo nhân vật '{nickname}'...")));
            if let Err(e) = p.create_character(sess, &nickname, male, old_player).await {
                return send(NetEvent::Error(e.to_string()));
            }
            let road_key = sess.key.clone();
            match p.request_login(sess, &road_key, &nickname).await {
                Ok(Some(info)) => {
                    *http_info = Some(info.clone());
                    fetch_servers_and_data(p, info, ev).await;
                }
                Ok(None) => send(NetEvent::Error("Tạo nhân vật xong nhưng Login.ashx chưa trả dữ liệu.".into())),
                Err(e) => send(NetEvent::Error(e.to_string())),
            }
        }
        NetCommand::ConnectServer { port, mode } => {
            let (Some(p), Some(sess), Some(info)) = (portal.as_ref(), session.as_ref(), http_info.as_ref()) else {
                return send(NetEvent::Error("Thiếu phiên đăng nhập.".into()));
            };
            send(NetEvent::Status(format!("Đang kết nối cổng {port} ({mode:?})...")));
            match GameConnection::connect(p, port, mode).await {
                Ok(mut c) => {
                    let active = c.active_mode();
                    if let Err(e) = c.send_login(&sess.user, &info.road_key).await {
                        return send(NetEvent::Error(format!("Gửi gói LOGIN thất bại: {e}")));
                    }
                    send(NetEvent::Connected { mode: active, port });
                    *conn = Some(c);
                }
                Err(e) => send(NetEvent::Error(e.to_string())),
            }
        }
        NetCommand::Disconnect => {
            *conn = None;
            send(NetEvent::Disconnected("Đã ngắt kết nối.".into()));
        }
        _ => {
            send(NetEvent::Error("Chưa kết nối vào máy chủ game.".into()));
        }
    }
}

async fn fetch_servers_and_data(
    portal: &PortalClient,
    info: HttpLoginInfo,
    ev: &EventSender,
) {
    match portal.server_list().await {
        Ok(servers) => ev.send(NetEvent::ServerList { info, servers }),
        Err(e) => {
            ev.send(NetEvent::Error(format!("Không lấy được ServerList: {e}")));
            return;
        }
    }

    ev.send(NetEvent::Status("Đang tải dữ liệu XML game (cache cục bộ)...".into()));
    let cache_dir = PathBuf::from("cache/xml");
    match GameData::load_from_server(portal.base_url(), Some(&cache_dir)).await {
        Ok(data) => {
            let items = data.items.len();
            let maps = data.maps.len();
            let balls = data.balls.len();
            ev.send(NetEvent::GameDataLoaded {
                items,
                maps,
                balls,
                data,
            });
        }
        Err(e) => ev.send(NetEvent::PacketLog(format!("Cảnh báo: không tải được XML: {e}"))),
    }

    // Stream audio, hall backdrop, all 10 UI SWF atlases, and default combat VFX in background
    let base_url = portal.base_url().clone();
    let ev_bg = ev.clone();
    tokio::spawn(async move {
        if let Some(swf_bytes) = fetch_cached_bytes(
            &base_url,
            "flash/audio.swf",
            &PathBuf::from("cache/sound/audio.swf"),
        )
        .await
        {
            ev_bg.send(NetEvent::SfxBankLoaded(swf_bytes));
        }
        if let Some(bgm_bytes) = fetch_cached_bytes(
            &base_url,
            "resource/sound/062.flv",
            &PathBuf::from("cache/sound/062.flv"),
        )
        .await
        {
            ev_bg.send(NetEvent::BgmLoaded {
                track_id: "062".into(),
                bytes: bgm_bytes,
            });
        }
        if let Some(hall_swf) = fetch_cached_bytes(
            &base_url,
            "flash/ui/vietnam/swf/hall.swf",
            &PathBuf::from("cache/ui/hall.swf"),
        )
        .await
        {
            if let Some(bmp) = crate::ui_assets::extract_hall_background(&hall_swf) {
                ev_bg.send(NetEvent::HallBgLoaded(bmp));
            }
        }

        let ui_packs: &[(&str, &[&str])] = &[
            ("toolbar", crate::ui_assets::TOOLBAR_SYMBOLS),
            ("roomlist", crate::ui_assets::ROOMLIST_SYMBOLS),
            ("room", crate::ui_assets::ROOM_SYMBOLS),
            ("game", crate::ui_assets::GAME_HUD_SYMBOLS),
            ("gameover", crate::ui_assets::GAMEOVER_SYMBOLS),
            ("bagandinfo2", crate::ui_assets::BAG_SYMBOLS),
            ("shop", crate::ui_assets::SHOP_SYMBOLS),
            ("store", crate::ui_assets::STORE_SYMBOLS),
            ("email", crate::ui_assets::EMAIL_SYMBOLS),
            ("quest", crate::ui_assets::QUEST_SYMBOLS),
        ];
        for &(swf_name, symbols) in ui_packs {
            let rel = format!("flash/ui/vietnam/swf/{swf_name}.swf");
            let cache = PathBuf::from(format!("cache/ui/{swf_name}.swf"));
            if let Some(bytes) = fetch_cached_bytes(&base_url, &rel, &cache).await {
                let extracted = crate::ui_assets::extract_swf_symbols(&bytes, symbols);
                if !extracted.is_empty() {
                    ev_bg.send(NetEvent::UiAtlasLoaded(extracted));
                }
            }
        }

        if let Some(bytes) = fetch_cached_bytes(
            &base_url,
            "resource/image/skill/1.swf",
            &PathBuf::from("cache/combat/skill_1.swf"),
        )
        .await
        {
            let frames = crate::ui_assets::extract_swf_frames(&bytes, 24, 12, true);
            if !frames.is_empty() {
                ev_bg.send(NetEvent::CombatAnimLoaded {
                    key: "proj:default".into(),
                    frames,
                });
            }
        }
        if let Some(bytes) = fetch_cached_bytes(
            &base_url,
            "resource/image/skilleffect/effect001.swf",
            &PathBuf::from("cache/combat/effect001.swf"),
        )
        .await
        {
            let frames = crate::ui_assets::extract_swf_frames(&bytes, 24, 16, false);
            if !frames.is_empty() {
                ev_bg.send(NetEvent::CombatAnimLoaded {
                    key: "pow:default".into(),
                    frames,
                });
            }
        }
    });
}

async fn fetch_cached_bytes(
    base_url: &ddtank_net::PortalUrl,
    rel_path: &str,
    cache_path: &PathBuf,
) -> Option<Vec<u8>> {
    if cache_path.exists() {
        return std::fs::read(cache_path).ok();
    }
    let http = reqwest::Client::new();
    let url = base_url.join(rel_path).ok()?;
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?.to_vec();
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(cache_path, &bytes);
    Some(bytes)
}

async fn fetch_map_bitmaps(
    portal: &PortalClient,
    map_id: i32,
) -> (Option<RgbaBitmap>, Option<RgbaBitmap>, Option<RgbaBitmap>) {
    let http = reqwest::Client::new();
    let cache_dir = PathBuf::from(format!("cache/maps/{map_id}"));
    let back_rel = format!("resource/image/map/{map_id}/back.jpg");
    let fore_rel = format!("resource/image/map/{map_id}/fore.png");
    let dead_rel = format!("resource/image/map/{map_id}/dead.png");
    let back_cache = cache_dir.join("back.jpg");
    let fore_cache = cache_dir.join("fore.png");
    let dead_cache = cache_dir.join("dead.png");
    tokio::join!(
        fetch_cached_image(&http, portal.base_url(), &back_rel, &back_cache),
        fetch_cached_image(&http, portal.base_url(), &fore_rel, &fore_cache),
        fetch_cached_image(&http, portal.base_url(), &dead_rel, &dead_cache),
    )
}

async fn fetch_cached_image(
    http: &reqwest::Client,
    base_url: &ddtank_net::PortalUrl,
    rel_path: &str,
    cache_path: &PathBuf,
) -> Option<RgbaBitmap> {
    let raw = if cache_path.exists() {
        std::fs::read(cache_path).ok()?
    } else {
        let url = base_url.join(rel_path).ok()?;
        let resp = http.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let bytes = resp.bytes().await.ok()?.to_vec();
        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(cache_path, &bytes);
        bytes
    };

    let img = image::load_from_memory(&raw).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(RgbaBitmap {
        width,
        height,
        pixels: img.into_raw(),
    })
}

async fn fetch_composite_avatar(
    base_url: &ddtank_net::PortalUrl,
    style: &str,
    male: bool,
) -> Option<RgbaBitmap> {
    let http = reqwest::Client::new();
    let candidate_layers = crate::avatar::style_layer_candidates(style, male);
    let mut bitmaps = Vec::new();
    for candidates in candidate_layers {
        for rel in candidates {
            let safe_rel = rel.replace('/', "_");
            let cache_path = PathBuf::from(format!("cache/equip/{safe_rel}"));
            if let Some(bmp) = fetch_cached_image(&http, base_url, &rel, &cache_path).await {
                bitmaps.push(bmp);
                break;
            }
        }
    }
    if bitmaps.is_empty() {
        None
    } else {
        Some(crate::avatar::composite_layers(&bitmaps))
    }
}

async fn fetch_item_icon(
    base_url: &ddtank_net::PortalUrl,
    category_id: i32,
    pic: &str,
    male: bool,
) -> Option<RgbaBitmap> {
    let http = reqwest::Client::new();
    for rel in crate::avatar::item_icon_candidates(category_id, pic, male) {
        let safe_rel = rel.replace('/', "_");
        let cache_path = PathBuf::from(format!("cache/icons/{safe_rel}"));
        if let Some(bmp) = fetch_cached_image(&http, base_url, &rel, &cache_path).await {
            return Some(bmp);
        }
    }
    None
}
