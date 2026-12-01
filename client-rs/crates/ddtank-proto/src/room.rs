use crate::codes::code;
use crate::packet::{PackageIn, PackageOut};
use crate::ProtoError;

/// Sub-opcodes for `ePackageType::GAME_ROOM` (94).
pub mod room_cmd {
    pub const CREATE: u8 = 0;
    pub const LOGIN: u8 = 1;
    pub const SETUP_CHANGE: u8 = 2;
    pub const KICK: u8 = 3;
    pub const ADD_PLAYER: u8 = 4;
    pub const REMOVE_PLAYER: u8 = 5;
    pub const TEAM: u8 = 6;
    pub const GAME_START: u8 = 7;
    pub const ROOMLIST_UPDATE: u8 = 9;
    pub const UPDATE_PLACES: u8 = 10;
    pub const PICKUP_CANCEL: u8 = 11;
    pub const PICKUP_STYLE: u8 = 12;
    pub const PICKUP_WAIT: u8 = 13;
    pub const PLAYER_STATE_CHANGE: u8 = 15;
}

/// Chat message (`SCENE_CHAT = 19`).
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub sender_id: i32,
    pub channel: u8,
    pub team_only: bool,
    pub sender: String,
    pub text: String,
}

/// Room entry in `ROOMLIST_UPDATE` or `GAME_ROOM_CREATE`.
#[derive(Debug, Clone)]
pub struct RoomSummary {
    pub room_id: i32,
    pub room_type: u8,
    pub time_mode: u8,
    pub player_count: u8,
    pub places_count: u8,
    pub need_password: bool,
    pub map_id: i32,
    pub is_playing: bool,
    pub name: String,
    pub game_type: u8,
    pub hard_level: u8,
}

/// Player info in `GAME_ROOM_ADDPLAYER`.
#[derive(Debug, Clone)]
pub struct RoomPlayer {
    pub player_id: i32,
    pub slot: u8,
    pub team: u8,
    pub grade: i32,
    pub nickname: String,
    pub vip_level: i32,
    pub sex: bool,
    pub style: String,
    pub weapon_template_id: i32,
}

/// Parsed inbound event from `GAME_ROOM` (code 94).
#[derive(Debug, Clone)]
pub enum RoomEvent {
    RoomList {
        total: i32,
        rooms: Vec<RoomSummary>,
    },
    Created(RoomSummary),
    PlayerAdded(RoomPlayer),
    PlayerRemoved {
        player_id: i32,
        zone_id: i32,
    },
    PlayerStates(Vec<u8>),
    Other(u8),
}

/// Builds a `SCENE_CHAT` (19) packet. `channel`: 5 = current/hall, 3 = room/team, 1 = big bugle.
pub fn build_scene_chat(channel: u8, team_only: bool, sender_nick: &str, text: &str) -> PackageOut {
    let mut pkt = PackageOut::new(code::SCENE_CHAT);
    pkt.write_u8(channel);
    pkt.write_bool(team_only);
    pkt.write_utf(sender_nick);
    pkt.write_utf(text);
    pkt
}

/// Parses an inbound `SCENE_CHAT` (19) packet (`SceneChatHandler.cs` prepends `i32 ZoneId`).
pub fn parse_scene_chat(pkt: &mut PackageIn) -> Result<ChatMessage, ProtoError> {
    let _zone_id = pkt.read_i32()?;
    let channel = pkt.read_u8()?;
    let team_only = pkt.read_bool()?;
    let sender = pkt.read_utf()?;
    let text = pkt.read_utf()?;
    Ok(ChatMessage {
        sender_id: pkt.client_id,
        channel,
        team_only,
        sender,
        text,
    })
}

/// Requests the room list (`hall_type`: 1 = Match/PvP, 2 = PvE).
pub fn build_room_list_request(hall_type: i32, filter: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::ROOMLIST_UPDATE as i32);
    pkt.write_i32(hall_type);
    pkt.write_i32(filter);
    pkt
}

/// Creates a new room (`room_type`: 0 = Match, 1 = Freedom; `time_type`: 2 = 7s, 3 = 10s).
pub fn build_room_create(room_type: u8, time_type: u8, name: &str, password: &str) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::CREATE as i32);
    pkt.write_u8(room_type);
    pkt.write_u8(time_type);
    pkt.write_utf(name);
    pkt.write_utf(password);
    pkt
}

/// Joins an existing room by ID (`hall_type`: 1 = Match/PvP, 2 = PvE).
pub fn build_room_join(hall_type: i32, room_id: i32, password: &str) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::LOGIN as i32);
    pkt.write_bool(false); // isInvite
    pkt.write_i32(hall_type);
    pkt.write_i32(-1); // join specific room_id
    pkt.write_i32(room_id);
    pkt.write_utf(password);
    pkt
}

/// Leaves the current room.
pub fn build_room_leave() -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::REMOVE_PLAYER as i32);
    pkt
}

/// Updates ready state (`0` = not ready, `1` = ready).
pub fn build_room_ready(ready: bool) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::PLAYER_STATE_CHANGE as i32);
    pkt.write_u8(u8::from(ready));
    pkt
}

/// Updates room map, mode, and difficulty (host only, `GAME_ROOM_SETUP_CHANGE = 2`).
///
/// For PvE (`room_type = 4`): `hard_level` is `0` = Easy, `1` = Normal, `2` = Hard, `3` = Terror.
pub fn build_room_setup_change(
    map_id: i32,
    room_type: u8,
    name: &str,
    password: &str,
    time_mode: u8,
    hard_level: u8,
) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::SETUP_CHANGE as i32);
    pkt.write_i32(map_id);
    pkt.write_u8(room_type);
    pkt.write_bool(false); // isOpenBoss
    pkt.write_utf(password);
    pkt.write_utf(name);
    pkt.write_u8(time_mode);
    pkt.write_u8(hard_level);
    pkt.write_i32(0); // levelLimits
    pkt.write_bool(false); // isCrosszone
    pkt
}

/// Starts the game (host only). `bot_count` is 0..=4 for match rooms.
pub fn build_room_start(bot_count: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_ROOM);
    pkt.write_i32(room_cmd::GAME_START as i32);
    pkt.write_i32(bot_count.clamp(0, 4));
    pkt
}

/// Parses an inbound `GAME_ROOM` (94) packet.
pub fn parse_room_event(pkt: &mut PackageIn) -> Result<RoomEvent, ProtoError> {
    let sub = pkt.read_u8()?;
    match sub {
        room_cmd::ROOMLIST_UPDATE => {
            let total = pkt.read_i32()?;
            let count = pkt.read_i32()?.max(0) as usize;
            let mut rooms = Vec::with_capacity(count);
            for _ in 0..count {
                let room_id = pkt.read_i32()?;
                let room_type = pkt.read_u8()?;
                let time_mode = pkt.read_u8()?;
                let player_count = pkt.read_u8()?;
                let _viewer_cnt = pkt.read_u8()?;
                let _max_viewer_cnt = pkt.read_u8()?;
                let places_count = pkt.read_u8()?;
                let need_password = pkt.read_bool()?;
                let map_id = pkt.read_i32()?;
                let is_playing = pkt.read_bool()?;
                let name = pkt.read_utf()?;
                let game_type = pkt.read_u8()?;
                let hard_level = pkt.read_u8()?;
                let _level_limits = pkt.read_i32()?;
                let _is_open_boss = pkt.read_bool()?;
                rooms.push(RoomSummary {
                    room_id,
                    room_type,
                    time_mode,
                    player_count,
                    places_count,
                    need_password,
                    map_id,
                    is_playing,
                    name,
                    game_type,
                    hard_level,
                });
            }
            Ok(RoomEvent::RoomList { total, rooms })
        }
        room_cmd::CREATE => {
            let room_id = pkt.read_i32()?;
            let room_type = pkt.read_u8()?;
            let hard_level = pkt.read_u8()?;
            let time_mode = pkt.read_u8()?;
            let player_count = pkt.read_u8()?;
            let _viewer_cnt = pkt.read_u8()?;
            let places_count = pkt.read_u8()?;
            let need_password = pkt.read_bool()?;
            let map_id = pkt.read_i32()?;
            let is_playing = pkt.read_bool()?;
            let name = pkt.read_utf()?;
            let game_type = pkt.read_u8()?;
            Ok(RoomEvent::Created(RoomSummary {
                room_id,
                room_type,
                time_mode,
                player_count,
                places_count,
                need_password,
                map_id,
                is_playing,
                name,
                game_type,
                hard_level,
            }))
        }
        room_cmd::ADD_PLAYER => {
            let _in_room = pkt.read_bool()?;
            let slot = pkt.read_u8()?;
            let team = pkt.read_u8()?;
            let _unknown = pkt.read_bool()?;
            let grade = pkt.read_i32()?;
            let _offer = pkt.read_i32()?;
            let _hide = pkt.read_i32()?;
            let _repute = pkt.read_i32()?;
            let _ping = pkt.read_i32()?;
            let _zone_id = pkt.read_i32()?;
            let player_id = pkt.read_i32()?;
            let nickname = pkt.read_utf()?;
            let _vip_type = pkt.read_u8()?;
            let vip_level = pkt.read_i32()?;
            let sex = pkt.read_bool()?;
            let style = pkt.read_utf()?;
            let _colors = pkt.read_utf()?;
            let _skin = pkt.read_utf()?;
            let weapon_template_id = pkt.read_i32()?;
            Ok(RoomEvent::PlayerAdded(RoomPlayer {
                player_id,
                slot,
                team,
                grade,
                nickname,
                vip_level,
                sex,
                style,
                weapon_template_id,
            }))
        }
        room_cmd::REMOVE_PLAYER => {
            let zone_id = pkt.read_i32()?;
            Ok(RoomEvent::PlayerRemoved {
                player_id: pkt.client_id,
                zone_id,
            })
        }
        room_cmd::PLAYER_STATE_CHANGE => {
            let mut states = Vec::with_capacity(pkt.remaining());
            while pkt.remaining() > 0 {
                states.push(pkt.read_u8()?);
            }
            Ok(RoomEvent::PlayerStates(states))
        }
        other => Ok(RoomEvent::Other(other)),
    }
}
