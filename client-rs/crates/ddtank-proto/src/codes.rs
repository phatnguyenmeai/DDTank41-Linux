/// Packet opcodes (`ePackageType` from `Game.Server/Packets/ePackageType.cs` and `ePackageType.as`).
pub mod code {
    pub const LOGIN: u16 = 1;
    pub const KIT_USER: u16 = 2;
    pub const SYS_MESSAGE: u16 = 3;
    pub const PING: u16 = 4;
    pub const SYS_DATE: u16 = 5;
    pub const SYS_NOTICE: u16 = 10;
    pub const EDITION_ERROR: u16 = 12;
    pub const SCENE_LOGIN: u16 = 16;
    pub const SCENE_CHAT: u16 = 19;
    pub const SCENE_FACE: u16 = 20;
    pub const SCENE_CHANNEL_CHANGE: u16 = 24;
    pub const CHANGE_NICKNAME: u16 = 33;
    pub const UPDATE_PRIVATE_INFO: u16 = 38;
    pub const BUY_GOODS: u16 = 44;
    pub const CHANGE_PLACE_GOODS: u16 = 49;
    pub const ITEM_STRENGTHEN: u16 = 59;
    pub const UPDATE_PLAYER_INFO: u16 = 67;
    pub const UPDATE_PLAYER_PROPERTY: u16 = 164;
    pub const ITEM_STORE: u16 = 79;
    pub const GRID_GOODS: u16 = 64;
    pub const GRID_PROP: u16 = 65;
    pub const PROP_USE: u16 = 66;
    pub const PET: u16 = 68;
    pub const EDICTUM_GET_SERVION: u16 = 75;
    pub const GAME_MISSION_START: u16 = 82;
    pub const GAME_CMD: u16 = 91;
    pub const GAME_ROOM: u16 = 94;
    pub const SCENE_ADD_USER: u16 = 18;
    pub const DELETE_MAIL: u16 = 112;
    pub const GET_MAIL_ATTACHMENT: u16 = 113;
    pub const MAIL_RESPONSE: u16 = 117;
    pub const CONSORTIA_CMD: u16 = 129;
    pub const DAILY_AWARD: u16 = 13;
    pub const ACTIVE_SYSTEM: u16 = 145;
    pub const IM_CMD: u16 = 160;
    pub const QUEST_UPDATE: u16 = 178;
    pub const QUEST_FINISH: u16 = 179;
    pub const CHECK_CODE: u16 = 200;
    pub const GAME_ROOM_LIST: u16 = 95;
}

/// Returns a readable name for common packet opcodes.
pub fn code_name(code: u16) -> &'static str {
    match code {
        code::LOGIN => "LOGIN",
        code::KIT_USER => "KIT_USER",
        code::SYS_MESSAGE => "SYS_MESSAGE",
        code::PING => "PING",
        code::SYS_DATE => "SYS_DATE",
        code::SYS_NOTICE => "SYS_NOTICE",
        code::EDITION_ERROR => "EDITION_ERROR",
        code::DAILY_AWARD => "DAILY_AWARD",
        code::SCENE_LOGIN => "SCENE_LOGIN",
        code::SCENE_CHAT => "SCENE_CHAT",
        code::SCENE_FACE => "SCENE_FACE",
        code::SCENE_CHANNEL_CHANGE => "SCENE_CHANNEL_CHANGE",
        code::CHANGE_NICKNAME => "CHANGE_NICKNAME",
        code::UPDATE_PRIVATE_INFO => "UPDATE_PRIVATE_INFO",
        code::BUY_GOODS => "BUY_GOODS",
        code::CHANGE_PLACE_GOODS => "CHANGE_PLACE_GOODS",
        code::ITEM_STRENGTHEN => "ITEM_STRENGTHEN",
        code::GRID_GOODS => "GRID_GOODS",
        code::GRID_PROP => "GRID_PROP",
        code::PROP_USE => "PROP_USE",
        code::UPDATE_PLAYER_INFO => "UPDATE_PLAYER_INFO",
        code::PET => "PET",
        code::EDICTUM_GET_SERVION => "EDICTUM_GET_SERVION",
        code::ITEM_STORE => "ITEM_STORE",
        code::GAME_MISSION_START => "GAME_MISSION_START",
        code::GAME_CMD => "GAME_CMD",
        code::GAME_ROOM => "GAME_ROOM",
        code::GAME_ROOM_LIST => "GAME_ROOM_LIST",
        code::DELETE_MAIL => "DELETE_MAIL",
        code::GET_MAIL_ATTACHMENT => "GET_MAIL_ATTACHMENT",
        code::MAIL_RESPONSE => "MAIL_RESPONSE",
        code::CONSORTIA_CMD => "CONSORTIA_CMD",
        code::ACTIVE_SYSTEM => "ACTIVE_SYSTEM",
        code::IM_CMD => "IM_CMD",
        code::UPDATE_PLAYER_PROPERTY => "UPDATE_PLAYER_PROPERTY",
        code::QUEST_UPDATE => "QUEST_UPDATE",
        code::QUEST_FINISH => "QUEST_FINISH",
        code::CHECK_CODE => "CHECK_CODE",
        _ => "UNKNOWN",
    }
}
