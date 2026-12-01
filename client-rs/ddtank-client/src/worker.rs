use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use ddtank_data::GameData;
use ddtank_net::{GameConnection, GameSession, HttpLoginInfo, PortalClient, ServerEntry, TransportMode};
use ddtank_proto::{
    build_game_direction, build_game_fire, build_game_load_progress, build_game_move,
    build_game_skip, build_room_create, build_room_join, build_room_leave,
    build_room_list_request, build_room_ready, build_room_start, build_scene_chat, code,
    code_name, parse_battle_event, parse_login_response, parse_room_event, parse_scene_chat,
    BattleEvent, ChatMessage, LoginSummary, PackageOut, RoomEvent,
};
use tokio::sync::mpsc as tokio_mpsc;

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
    Connected {
        mode: TransportMode,
        port: u16,
    },
    LoginSuccess(LoginSummary),
    Room(RoomEvent),
    Battle(BattleEvent),
    Chat(ChatMessage),
    PacketLog(String),
    Disconnected(String),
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
                    let send = |evt: NetEvent| {
                        let _ = evt_tx.send(evt);
                        repaint();
                    };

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
                                        Some(other) => {
                                            conn = None;
                                            handle_command(other, &mut portal, &mut session, &mut http_info, &mut conn, &send).await;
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
                                                code::GAME_ROOM_LIST => {
                                                    let _ = active_conn.send_packet(&build_room_list_request(1, 10000)).await;
                                                }
                                                code::GAME_ROOM => match parse_room_event(&mut p) {
                                                    Ok(evt) => send(NetEvent::Room(evt)),
                                                    Err(e) => send(NetEvent::PacketLog(format!("GAME_ROOM parse err: {e}"))),
                                                },
                                                code::GAME_CMD => match parse_battle_event(&mut p) {
                                                    Ok(evt) => {
                                                        if matches!(evt, BattleEvent::GameLoad { .. }) {
                                                            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                                                            let _ = active_conn
                                                                .send_packet(&build_game_load_progress(100))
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
                            handle_command(cmd, &mut portal, &mut session, &mut http_info, &mut conn, &send).await;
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
    send: &impl Fn(NetEvent),
) {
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
                    fetch_servers_and_data(&p, info, send).await;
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
                    fetch_servers_and_data(p, info, send).await;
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
    send: &impl Fn(NetEvent),
) {
    match portal.server_list().await {
        Ok(servers) => send(NetEvent::ServerList { info, servers }),
        Err(e) => {
            send(NetEvent::Error(format!("Không lấy được ServerList: {e}")));
            return;
        }
    }

    send(NetEvent::Status("Đang tải dữ liệu XML game (cache cục bộ)...".into()));
    let cache_dir = PathBuf::from("cache/xml");
    match GameData::load_from_server(portal.base_url(), Some(&cache_dir)).await {
        Ok(data) => {
            let items = data.items.len();
            let maps = data.maps.len();
            let balls = data.balls.len();
            send(NetEvent::GameDataLoaded {
                items,
                maps,
                balls,
                data,
            });
        }
        Err(e) => send(NetEvent::PacketLog(format!("Cảnh báo: không tải được XML: {e}"))),
    }
}
