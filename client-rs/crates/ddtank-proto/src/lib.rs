pub mod battle;
pub mod cipher;
pub mod codes;
pub mod inventory;
pub mod login;
pub mod packet;
pub mod room;
pub mod social;

use thiserror::Error;

pub use battle::{
    bomb_action, build_game_direction, build_game_fire, build_game_fly, build_game_load_progress,
    build_game_mission_start, build_game_move, build_game_skip, build_game_stunt,
    build_game_take_card, parse_battle_event, tank_cmd, BattleEvent, BattlePlayerInit, BombAction,
    BombFlight, FighterStart, PlayerBattleResult, TurnPlayerState,
};
pub use cipher::{CipherState, DEFAULT_KEY};
pub use codes::{code, code_name};
pub use inventory::{
    bag_type, build_buy_goods, build_change_item_place, build_item_strengthen, parse_grid_goods,
    parse_private_info, InventoryItem, InventoryUpdate, PrivateInfoUpdate,
};
pub use login::{
    build_http_login_param, build_login_packet, parse_login_response, LoginSummary, CLIENT_VERSION,
};
pub use packet::{checksum, PackageIn, PackageOut, PacketDateTime, HEADER_MAGIC, HEADER_SIZE, MAX_PACKET_SIZE};
pub use room::{
    build_room_create, build_room_join, build_room_leave, build_room_list_request,
    build_room_ready, build_room_setup_change, build_room_start, build_scene_chat,
    parse_room_event, parse_scene_chat, room_cmd, ChatMessage, RoomEvent, RoomPlayer, RoomSummary,
};
pub use social::{
    build_mail_delete, build_mail_get_attach, build_quest_finish, parse_quest_update,
    QuestProgress,
};

#[derive(Debug, Error)]
pub enum ProtoError {
    #[error("unexpected end of packet buffer")]
    UnexpectedEof,
    #[error("invalid packet magic: 0x{0:04X}")]
    InvalidMagic(u16),
    #[error("packet too large: {0} bytes")]
    PacketTooLarge(usize),
    #[error("crypto error: {0}")]
    Crypto(String),
}
