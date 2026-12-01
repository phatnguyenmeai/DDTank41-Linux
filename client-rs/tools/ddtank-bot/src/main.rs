use std::time::Duration;

use clap::{Parser, ValueEnum};
use ddtank_net::{GameConnection, PortalClient, TransportMode};
use ddtank_proto::{
    bomb_action, build_game_fire, build_game_load_progress, build_game_mission_start,
    build_room_create, build_room_list_request, build_room_setup_change, build_room_start,
    build_scene_chat, code, code_name, parse_battle_event, parse_grid_goods, parse_login_response,
    parse_private_info, parse_room_event, parse_scene_chat, BattleEvent, PackageOut, RoomEvent,
};
use tokio::time::Instant;
use tracing::{error, info, warn};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliTransport {
    Auto,
    Tcp,
    Ws,
}

impl From<CliTransport> for TransportMode {
    fn from(value: CliTransport) -> Self {
        match value {
            CliTransport::Auto => TransportMode::Auto,
            CliTransport::Tcp => TransportMode::Tcp,
            CliTransport::Ws => TransportMode::WebSocket,
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "ddtank-bot", about = "Headless Rust DDTank protocol test client")]
struct Args {
    /// Portal URL, e.g. http://127.0.0.1:16200 or https://game.example.com
    #[arg(long, default_value = "http://127.0.0.1:16200")]
    server: String,

    /// Account username
    #[arg(long)]
    user: String,

    /// Account password
    #[arg(long)]
    password: String,

    /// Transport mode: auto (try TCP then WebSocket), tcp, or ws
    #[arg(long, value_enum, default_value_t = CliTransport::Auto)]
    transport: CliTransport,

    /// Register account and create character automatically if needed
    #[arg(long)]
    register: bool,

    /// Character nickname when creating a new character (defaults to --user)
    #[arg(long)]
    nick: Option<String>,

    /// Create a room with this name right after login
    #[arg(long)]
    create_room: Option<String>,

    /// Start a 1v1 PvP battle with 1 bot right after creating the room
    #[arg(long)]
    start_battle: bool,

    /// Create a PvE dungeon room (room_type=4), setup map/difficulty, and start it
    #[arg(long)]
    start_pve: bool,

    /// PvE dungeon map ID (1=Kiến Ma, 2=Gà Rừng, 3=Bộ Lạc Tà Thần, 4=Pháo Đài Hắc Ám, 5=Hang Rồng)
    #[arg(long, default_value_t = 1)]
    pve_map: i32,

    /// PvE difficulty (0=Easy, 1=Normal, 2=Hard, 3=Terror)
    #[arg(long, default_value_t = 0)]
    pve_hard: u8,

    /// Request PvP room list right after login
    #[arg(long)]
    list_rooms: bool,

    /// Send a chat message right after login/room creation
    #[arg(long)]
    chat: Option<String>,

    /// Stop after N seconds (0 = run until disconnected)
    #[arg(long, default_value_t = 0)]
    duration: u64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ddtank_bot=info,ddtank_net=info".into()),
        )
        .init();

    let args = Args::parse();
    let portal = PortalClient::new(&args.server)?;

    if args.register {
        match portal.register(&args.user, &args.password).await? {
            true => info!("Registered new account '{}'", args.user),
            false => info!("Account '{}' already exists", args.user),
        }
    }

    let session = portal.login(&args.user, &args.password).await?;
    info!("Portal login OK (user='{}', key_len={})", session.user, session.key.len());

    let nick = args.nick.as_deref().unwrap_or(&args.user);
    // Use the portal one-time key as the Road login key as well (same as Flash client).
    let road_key = session.key.clone();
    let http_info = match portal.request_login(&session, &road_key, nick).await? {
        Some(info) if !info.is_first && info.player_id > 0 && !info.nickname.is_empty() => info,
        other => {
            if !args.register {
                return Err(format!(
                    "Account '{}' has no character yet (re-run with --register to create one): {:?}",
                    args.user, other
                )
                .into());
            }
            info!("Account has no character yet; creating character '{nick}'...");
            portal.create_character(&session, nick, true, true).await?;
            portal
                .request_login(&session, &road_key, nick)
                .await?
                .ok_or("Request/Login.ashx still returned empty after character creation")?
        }
    };
    info!(
        "HTTP Login.ashx OK: player_id={} nickname='{}'",
        http_info.player_id, http_info.nickname
    );

    let servers = portal.server_list().await?;
    if servers.is_empty() {
        return Err("ServerList.ashx returned no servers".into());
    }
    for s in &servers {
        info!(
            "Server #{}: '{}' reported_ip={} port={} online={} state={}",
            s.id, s.name, s.reported_ip, s.port, s.online, s.state
        );
    }
    let target = &servers[0];

    let mut conn = GameConnection::connect(&portal, target.port, args.transport.into()).await?;
    info!(
        "Game socket opened via {:?} (port {})",
        conn.active_mode(),
        target.port
    );

    conn.send_login(&session.user, &http_info.road_key).await?;
    info!("Sent RSA-encrypted LOGIN packet, waiting for server response...");

    let deadline = if args.duration > 0 {
        Some(Instant::now() + Duration::from_secs(args.duration))
    } else {
        None
    };

    let mut logged_in = false;
    let mut actions_sent = false;
    let mut my_living_id: Option<i32> = None;
    let mut fired_once = false;

    loop {
        let next = if let Some(dl) = deadline {
            let rem = dl.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                info!("Duration reached, exiting cleanly (logged_in={logged_in})");
                break;
            }
            match tokio::time::timeout(rem, conn.recv_packet()).await {
                Ok(res) => res?,
                Err(_) => {
                    info!("Duration reached, exiting cleanly (logged_in={logged_in})");
                    break;
                }
            }
        } else {
            conn.recv_packet().await?
        };

        let Some(mut pkt) = next else {
            warn!("Server closed connection");
            break;
        };

        let name = code_name(pkt.code);
        match pkt.code {
            code::LOGIN => match parse_login_response(&mut pkt) {
                Ok(Ok(summary)) => {
                    logged_in = true;
                    info!(
                        "LOGIN SUCCESS! zone={} fight_power={} gold={} money={} gp={} vip={} consortia='{}'",
                        summary.zone_id,
                        summary.fight_power,
                        summary.gold,
                        summary.money,
                        summary.gp,
                        summary.vip_level,
                        summary.consortia_name
                    );
                }
                Ok(Err(msg)) => {
                    error!("LOGIN REJECTED: {msg}");
                }
                Err(e) => {
                    warn!("LOGIN packet parse error (len={}): {e}", pkt.length);
                }
            },
            code::GAME_ROOM_LIST => {
                info!("<- GAME_ROOM_LIST (login burst complete)");
                if !actions_sent {
                    actions_sent = true;
                    if args.list_rooms {
                        conn.send_packet(&build_room_list_request(1, 10000)).await?;
                        info!("-> Requested PvP room list");
                    }
                    if let Some(room_name) = &args.create_room {
                        let room_type = if args.start_pve { 4 } else { 0 };
                        conn.send_packet(&build_room_create(room_type, 2, room_name, ""))
                            .await?;
                        info!("-> Requested create room '{room_name}' (room_type={room_type})");
                    }
                    if let Some(msg) = &args.chat {
                        conn.send_packet(&build_scene_chat(5, false, &http_info.nickname, msg))
                            .await?;
                        info!("-> Sent chat: '{msg}'");
                    }
                }
            }
            code::GAME_ROOM => match parse_room_event(&mut pkt) {
                Ok(RoomEvent::RoomList { total, rooms }) => {
                    info!("<- ROOMLIST_UPDATE: total={total}, page_len={}", rooms.len());
                    for r in rooms {
                        info!(
                            "   Room #{}: '{}' ({}/{}, playing={})",
                            r.room_id, r.name, r.player_count, r.places_count, r.is_playing
                        );
                    }
                }
                Ok(RoomEvent::Created(r)) => {
                    info!("<- ROOM CREATED: #{} '{}' ({}/{}, type={})", r.room_id, r.name, r.player_count, r.places_count, r.room_type);
                    if args.start_pve {
                        conn.send_packet(&build_room_setup_change(
                            args.pve_map,
                            4,
                            &r.name,
                            "",
                            2,
                            args.pve_hard,
                        ))
                        .await?;
                        info!(
                            "-> Sent GAME_ROOM_SETUP_CHANGE (map_id={}, hard={})",
                            args.pve_map, args.pve_hard
                        );
                        tokio::time::sleep(Duration::from_millis(150)).await;
                        conn.send_packet(&build_room_start(0)).await?;
                        info!("-> Sent GAME_START (PvE)");
                    } else if args.start_battle {
                        conn.send_packet(&build_room_start(1)).await?;
                        info!("-> Sent GAME_START (bot_count=1)");
                    }
                }
                Ok(RoomEvent::PlayerAdded(p)) => {
                    info!(
                        "<- ROOM PLAYER ADDED: slot={} team={} '{}' (id={}, lv={}, weapon={})",
                        p.slot, p.team, p.nickname, p.player_id, p.grade, p.weapon_template_id
                    );
                }
                Ok(RoomEvent::PlayerRemoved { player_id, zone_id }) => {
                    info!("<- ROOM PLAYER REMOVED: player_id={player_id} zone={zone_id}");
                }
                Ok(RoomEvent::PlayerStates(states)) => {
                    info!("<- ROOM PLAYER STATES: {:?}", states);
                }
                Ok(RoomEvent::Other(sub)) => {
                    info!("<- GAME_ROOM sub={sub}");
                }
                Err(e) => warn!("GAME_ROOM parse error: {e}"),
            },
            code::GAME_CMD => match parse_battle_event(&mut pkt) {
                Ok(BattleEvent::GameCreate { players, .. }) => {
                    info!("<- BATTLE GAME_CREATE: {} fighters", players.len());
                    for p in &players {
                        if p.player_id == http_info.player_id {
                            my_living_id = Some(p.living_id);
                        }
                        info!(
                            "   Fighter living_id={} player_id={} '{}' team={} hp={}",
                            p.living_id, p.player_id, p.nickname, p.team, p.max_blood
                        );
                    }
                }
                Ok(BattleEvent::GameLoad { max_time, map_id }) => {
                    info!("<- BATTLE GAME_LOAD: map_id={map_id}, max_time={max_time} -> sending LOAD 100%");
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    conn.send_packet(&build_game_load_progress(100)).await?;
                }
                Ok(BattleEvent::LoadProgress { progress, player_id, .. }) => {
                    info!("<- BATTLE LOAD_PROGRESS: player={player_id} {progress}%");
                }
                Ok(BattleEvent::StartGame { fighters }) => {
                    info!("<- BATTLE START_GAME: {} fighters positioned", fighters.len());
                    for f in &fighters {
                        info!(
                            "   Start living_id={} pos=({},{}) dir={} hp={}/{}",
                            f.living_id, f.x, f.y, f.direction, f.blood, f.max_blood
                        );
                    }
                }
                Ok(BattleEvent::NextTurn {
                    active_living_id,
                    wind,
                    turn_index,
                    players,
                    ..
                }) => {
                    info!(
                        "<- BATTLE TURN #{turn_index}: active_living_id={active_living_id} wind={wind:+.1}"
                    );
                    if Some(active_living_id) == my_living_id && !fired_once {
                        if let Some(me) = players.iter().find(|p| p.living_id == active_living_id) {
                            fired_once = true;
                            info!("-> MY TURN! Firing from ({},{}) force=900 angle=-45", me.x, me.y);
                            conn.send_packet(&build_game_fire(me.x, me.y, 900, -45))
                                .await?;
                        }
                    }
                }
                Ok(BattleEvent::Fire {
                    shooter_living_id,
                    wind,
                    bombs,
                }) => {
                    info!(
                        "<- BATTLE FIRE by living_id={shooter_living_id} wind={wind:+.1} bombs={}",
                        bombs.len()
                    );
                    for b in &bombs {
                        let impact = b.actions.iter().find(|a| a.kind == bomb_action::BOMB);
                        info!(
                            "   Bomb #{} start=({},{}) v=({},{}) actions={} impact={:?}",
                            b.bomb_id,
                            b.x,
                            b.y,
                            b.vx,
                            b.vy,
                            b.actions.len(),
                            impact.map(|a| (a.p1, a.p2, a.time_ms))
                        );
                    }
                }
                Ok(BattleEvent::Health { living_id, blood, delta, .. }) => {
                    info!("<- BATTLE HEALTH living_id={living_id} blood={blood} delta={delta}");
                }
                Ok(BattleEvent::PlayerMove { living_id, x, y, .. }) => {
                    info!("<- BATTLE MOVE living_id={living_id} -> ({x},{y})");
                }
                Ok(BattleEvent::Direction { living_id, direction }) => {
                    info!("<- BATTLE DIRECTION living_id={living_id} dir={direction}");
                }
                Ok(BattleEvent::Dander { living_id, dander }) => {
                    info!("<- BATTLE DANDER living_id={living_id} dander={dander}");
                }
                Ok(BattleEvent::TakeCard { is_auto, index, template_id, count }) => {
                    info!("<- BATTLE TAKE_CARD idx={index} item={template_id} x{count} (auto={is_auto})");
                }
                Ok(BattleEvent::AddLiving {
                    living_id,
                    name,
                    x,
                    y,
                    blood,
                    max_blood,
                    team,
                    ..
                }) => {
                    info!(
                        "<- BATTLE ADD_LIVING id={living_id} '{name}' team={team} pos=({x},{y}) hp={blood}/{max_blood}"
                    );
                }
                Ok(BattleEvent::LivingMoveTo {
                    living_id,
                    to_x,
                    to_y,
                }) => {
                    info!("<- BATTLE LIVING_MOVETO id={living_id} -> ({to_x},{to_y})");
                }
                Ok(BattleEvent::LivingSay { living_id, message }) => {
                    info!("<- BATTLE LIVING_SAY id={living_id}: '{message}'");
                }
                Ok(BattleEvent::MissionInfo {
                    name,
                    description,
                    session_id,
                    total_missions,
                    total_turn,
                    total_count,
                    ..
                }) => {
                    info!(
                        "<- BATTLE MISSION_INFO [{session_id}/{total_missions}] '{name}': {description} (count={total_count}, max_turn={total_turn})"
                    );
                }
                Ok(BattleEvent::MissionPrepare) => {
                    info!("<- BATTLE MISSION_PREPARE -> sending GAME_MISSION_START");
                    conn.send_packet(&build_game_mission_start()).await?;
                }
                Ok(BattleEvent::MissionOver) => {
                    info!("<- BATTLE MISSION_OVER");
                }
                Ok(BattleEvent::GameOver { results }) => {
                    info!("<- BATTLE GAME_OVER ({} results)", results.len());
                    for r in results {
                        info!(
                            "   living_id={} win={} kills={} +{}gp cards={}",
                            r.living_id, r.is_win, r.total_kill, r.gain_gp, r.can_take_out
                        );
                    }
                }
                Ok(BattleEvent::Other(sub)) => {
                    info!("<- GAME_CMD sub={sub}");
                }
                Err(e) => warn!("GAME_CMD parse error: {e}"),
            },
            code::GRID_GOODS => match parse_grid_goods(&mut pkt) {
                Ok(inv) => {
                    let non_empty = inv.slots.iter().filter(|(_, it)| it.is_some()).count();
                    info!(
                        "<- GRID_GOODS bag={} slots={} ({} items)",
                        inv.bag_type,
                        inv.slots.len(),
                        non_empty
                    );
                    for (slot, it) in inv.slots.iter().filter_map(|(s, o)| o.as_ref().map(|i| (s, i))).take(4) {
                        info!(
                            "   [slot {slot}] tpl={} +{} x{}",
                            it.template_id, it.strengthen_level, it.count
                        );
                    }
                }
                Err(e) => warn!("GRID_GOODS parse error: {e}"),
            },
            code::UPDATE_PRIVATE_INFO => match parse_private_info(&mut pkt) {
                Ok(w) => info!(
                    "<- PRIVATE_INFO gold={} money={} medal={} gift={}",
                    w.gold, w.money, w.medal, w.gift_token
                ),
                Err(e) => warn!("PRIVATE_INFO parse error: {e}"),
            },
            code::SCENE_CHAT => match parse_scene_chat(&mut pkt) {
                Ok(m) => info!("<- CHAT [ch={}] {}: {}", m.channel, m.sender, m.text),
                Err(e) => warn!("SCENE_CHAT parse error: {e}"),
            },
            code::PING => {
                info!("<- PING, replying -> PING");
                conn.send_packet(&PackageOut::new(code::PING)).await?;
            }
            code::KIT_USER => {
                let reason = pkt.read_utf().unwrap_or_default();
                warn!("<- KIT_USER: {reason}");
            }
            code::SYS_MESSAGE => {
                let msg_type = pkt.read_i32().unwrap_or(0);
                let msg = pkt.read_utf().unwrap_or_default();
                info!("<- SYS_MESSAGE (type={msg_type}): {msg}");
            }
            code::SYS_DATE => {
                if let Ok(dt) = pkt.read_date() {
                    info!(
                        "<- SYS_DATE: {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                        dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second
                    );
                }
            }
            _ => {
                info!(
                    "<- {} (code={}, len={}, client_id={})",
                    name, pkt.code, pkt.length, pkt.client_id
                );
            }
        }
    }

    if !logged_in {
        return Err("Did not receive LOGIN success packet".into());
    }
    Ok(())
}
