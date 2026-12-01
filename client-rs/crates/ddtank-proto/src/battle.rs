use crate::codes::code;
use crate::packet::{PackageIn, PackageOut};
use crate::ProtoError;

/// Sub-opcodes for `ePackageType::GAME_CMD` (91) (`eTankCmdType`).
pub mod tank_cmd {
    pub const FIRE: u8 = 2;
    pub const BLAST: u8 = 3;
    pub const TURN: u8 = 6;
    pub const DIRECTION: u8 = 7;
    pub const GUN_ROTATION: u8 = 8;
    pub const MOVESTART: u8 = 9;
    pub const MOVESTOP: u8 = 10;
    pub const HEALTH: u8 = 11;
    pub const SKIPNEXT: u8 = 12;
    pub const DANDER: u8 = 14;
    pub const STUNT: u8 = 15;
    pub const LOAD: u8 = 16;
    pub const AIRPLANE: u8 = 40;
    pub const LIVING_MOVETO: u8 = 55;
    pub const LIVING_FALLING: u8 = 56;
    pub const LIVING_JUMP: u8 = 57;
    pub const LIVING_BEAT: u8 = 58;
    pub const LIVING_SAY: u8 = 59;
    pub const ADD_LIVING: u8 = 64;
    pub const TAKE_CARD: u8 = 98;
    pub const START_GAME: u8 = 99;
    pub const GAME_OVER: u8 = 100;
    pub const GAME_CREATE: u8 = 101;
    pub const GAME_LOAD: u8 = 103;
    pub const GAME_MISSION_OVER: u8 = 112;
    pub const GAME_MISSION_INFO: u8 = 113;
    pub const GAME_ALL_MISSION_OVER: u8 = 115;
    pub const GAME_MISSION_PREPARE: u8 = 116;
}

/// Bomb action types (`Game.Logic.Phy.Actions.ActionType`).
pub mod bomb_action {
    pub const PICK: i32 = 1;
    pub const BOMB: i32 = 2;
    pub const START_MOVE: i32 = 3;
    pub const FLY_OUT: i32 = 4;
    pub const KILL_PLAYER: i32 = 5;
    pub const DANDER: i32 = 10;
    pub const CURE: i32 = 11;
    pub const BOMBED: i32 = 17;
}

#[derive(Debug, Clone)]
pub struct BattlePlayerInit {
    pub player_id: i32,
    pub living_id: i32,
    pub nickname: String,
    pub sex: bool,
    pub style: String,
    pub team: i32,
    pub grade: i32,
    pub fight_power: i32,
    pub max_blood: i32,
    pub weapon_id: i32,
}

#[derive(Debug, Clone)]
pub struct FighterStart {
    pub living_id: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
    pub blood: i32,
    pub max_blood: i32,
    pub team: i32,
    pub dander: i32,
}

#[derive(Debug, Clone)]
pub struct TurnPlayerState {
    pub living_id: i32,
    pub is_living: bool,
    pub x: i32,
    pub y: i32,
    pub blood: i32,
    pub energy: i32,
    pub dander: i32,
}

#[derive(Debug, Clone)]
pub struct BombAction {
    pub time_ms: i32,
    pub kind: i32,
    pub p1: i32,
    pub p2: i32,
    pub p3: i32,
    pub p4: i32,
}

#[derive(Debug, Clone)]
pub struct BombFlight {
    pub bomb_id: i32,
    pub dig_map: bool,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub ball_id: i32,
    pub radii: i32,
    pub actions: Vec<BombAction>,
}

#[derive(Debug, Clone)]
pub struct PlayerBattleResult {
    pub living_id: i32,
    pub is_win: bool,
    pub grade: i32,
    pub gp: i32,
    pub total_kill: i32,
    pub gain_gp: i32,
    pub gain_offer: i32,
    pub can_take_out: i32,
}

/// Parsed inbound `GAME_CMD` (91) battle event.
#[derive(Debug, Clone)]
pub enum BattleEvent {
    GameCreate {
        room_type: i32,
        game_type: i32,
        time_type: i32,
        players: Vec<BattlePlayerInit>,
    },
    GameLoad {
        max_time: i32,
        map_id: i32,
    },
    LoadProgress {
        progress: i32,
        zone_id: i32,
        player_id: i32,
    },
    StartGame {
        fighters: Vec<FighterStart>,
    },
    NextTurn {
        active_living_id: i32,
        wind: f32,
        turn_time: i32,
        turn_index: i32,
        players: Vec<TurnPlayerState>,
    },
    Direction {
        living_id: i32,
        direction: i32,
    },
    Dander {
        living_id: i32,
        dander: i32,
    },
    PlayerMove {
        living_id: i32,
        move_type: u8,
        x: i32,
        y: i32,
        dir: u8,
        is_living: bool,
    },
    Fire {
        shooter_living_id: i32,
        wind: f32,
        bombs: Vec<BombFlight>,
    },
    Health {
        living_id: i32,
        kind: u8,
        blood: i32,
        delta: i32,
    },
    TakeCard {
        is_auto: bool,
        index: u8,
        template_id: i32,
        count: i32,
    },
    AddLiving {
        living_id: i32,
        kind: u8,
        name: String,
        model_id: String,
        x: i32,
        y: i32,
        blood: i32,
        max_blood: i32,
        team: i32,
        direction: i32,
    },
    LivingMoveTo {
        living_id: i32,
        to_x: i32,
        to_y: i32,
    },
    LivingSay {
        living_id: i32,
        message: String,
    },
    MissionInfo {
        id: i32,
        name: String,
        description: String,
        title: String,
        total_missions: i32,
        session_id: i32,
        total_turn: i32,
        total_count: i32,
    },
    MissionPrepare,
    MissionOver,
    GameOver {
        results: Vec<PlayerBattleResult>,
    },
    Other(u8),
}

/// Signals readiness for the next PvE mission stage (`GAME_MISSION_START`, code 82).
pub fn build_game_mission_start() -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_MISSION_START);
    pkt.write_bool(true);
    pkt
}

/// Sends battle loading progress (0..=100).
pub fn build_game_load_progress(percent: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::LOAD);
    pkt.write_i32(percent);
    pkt
}

/// Sets facing direction (`1` = right, `-1` = left).
pub fn build_game_direction(dir: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::DIRECTION);
    pkt.write_i32(dir);
    pkt
}

/// Moves player during their turn.
pub fn build_game_move(x: i32, y: i32, dir: u8, turn: i16) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::MOVESTART);
    pkt.write_bool(false); // recording
    pkt.write_u8(0); // walk
    pkt.write_i32(x);
    pkt.write_i32(y);
    pkt.write_u8(dir);
    pkt.write_bool(true); // isLiving
    pkt.write_i16(turn);
    pkt
}

/// Fires a shot from `(x, y)` with `force` (0..=2000) and `angle` (degrees).
pub fn build_game_fire(x: i32, y: i32, force: i32, angle: i32) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::FIRE);
    pkt.write_i32(x);
    pkt.write_i32(y);
    pkt.write_i32(force);
    pkt.write_i32(angle);
    pkt
}

/// Skips current turn.
pub fn build_game_skip() -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::SKIPNEXT);
    pkt.write_u8(0);
    pkt
}

/// Activates POW / special skill (`StuntCommand`, requires `dander >= 200`).
pub fn build_game_stunt() -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::STUNT);
    pkt
}

/// Activates paper airplane / fly skill (`FlyCommand`).
pub fn build_game_fly() -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::AIRPLANE);
    pkt
}

/// Flips a post-match reward card (`0..=8`).
pub fn build_game_take_card(index: u8) -> PackageOut {
    let mut pkt = PackageOut::new(code::GAME_CMD);
    pkt.write_u8(tank_cmd::TAKE_CARD);
    pkt.write_u8(index);
    pkt
}

fn decode_wind(positive: bool, v1: u8, v2: u8, v3: u8) -> f32 {
    let mag = (v1 as f32) * 10.0 + (v2 as f32) + (v3 as f32) * 0.1;
    if positive { mag } else { -mag }
}

/// Parses an inbound `GAME_CMD` (91) packet.
pub fn parse_battle_event(pkt: &mut PackageIn) -> Result<BattleEvent, ProtoError> {
    let sub = pkt.read_u8()?;
    match sub {
        tank_cmd::GAME_CREATE => {
            let room_type = pkt.read_i32()?;
            let game_type = pkt.read_i32()?;
            let time_type = pkt.read_i32()?;
            let count = pkt.read_i32()?.max(0) as usize;
            let mut players = Vec::with_capacity(count);
            for _ in 0..count {
                let _zone_id = pkt.read_i32()?;
                let _zone_name = pkt.read_utf()?;
                let player_id = pkt.read_i32()?;
                let nickname = pkt.read_utf()?;
                let _is_viewer = pkt.read_bool()?;
                let _vip_type = pkt.read_u8()?;
                let _vip_level = pkt.read_i32()?;
                let sex = pkt.read_bool()?;
                let _hide = pkt.read_i32()?;
                let style = pkt.read_utf()?;
                let _colors = pkt.read_utf()?;
                let _skin = pkt.read_utf()?;
                let grade = pkt.read_i32()?;
                let _repute = pkt.read_i32()?;
                let weapon_id = pkt.read_i32()?;
                if weapon_id != 0 {
                    let _refinery = pkt.read_i32()?;
                    let _weapon_name = pkt.read_utf()?;
                    let _weapon_date = pkt.read_date()?;
                }
                let _second_weapon = pkt.read_i32()?;
                let _nimbus = pkt.read_i32()?;
                let _is_show_consortia = pkt.read_bool()?;
                let _consortia_id = pkt.read_i32()?;
                let _consortia_name = pkt.read_utf()?;
                let _badge_id = pkt.read_i32()?;
                let _consortia_level = pkt.read_i32()?;
                let _consortia_repute = pkt.read_i32()?;
                let _win = pkt.read_i32()?;
                let _total = pkt.read_i32()?;
                let fight_power = pkt.read_i32()?;
                let _apprenticeship = pkt.read_i32()?;
                let _master_id = pkt.read_i32()?;
                let _master_str = pkt.read_utf()?;
                let _achievement = pkt.read_i32()?;
                let _honor = pkt.read_utf()?;
                let _offer = pkt.read_i32()?;
                let _daily_first = pkt.read_bool()?;
                let _daily_score = pkt.read_i32()?;
                let is_married = pkt.read_bool()?;
                if is_married {
                    let _spouse_id = pkt.read_i32()?;
                    let _spouse_name = pkt.read_utf()?;
                }
                for _ in 0..6 {
                    let _ = pkt.read_i32()?;
                }
                let team = pkt.read_i32()?;
                let living_id = pkt.read_i32()?;
                let max_blood = pkt.read_i32()?;
                let has_pet = pkt.read_i32()?;
                if has_pet != 0 {
                    let _place = pkt.read_i32()?;
                    let _tpl_id = pkt.read_i32()?;
                    let _pet_id = pkt.read_i32()?;
                    let _pet_name = pkt.read_utf()?;
                    let _user_id = pkt.read_i32()?;
                    let _level = pkt.read_i32()?;
                    let skill_cnt = pkt.read_i32()?.max(0) as usize;
                    for _ in 0..skill_cnt {
                        let _ = pkt.read_i32()?;
                        let _ = pkt.read_i32()?;
                    }
                }
                players.push(BattlePlayerInit {
                    player_id,
                    living_id,
                    nickname,
                    sex,
                    style,
                    team,
                    grade,
                    fight_power,
                    max_blood,
                    weapon_id,
                });
            }
            Ok(BattleEvent::GameCreate {
                room_type,
                game_type,
                time_type,
                players,
            })
        }
        tank_cmd::GAME_LOAD => {
            let max_time = pkt.read_i32()?;
            let map_id = pkt.read_i32()?;
            Ok(BattleEvent::GameLoad { max_time, map_id })
        }
        tank_cmd::LOAD => {
            let progress = pkt.read_i32()?;
            let zone_id = pkt.read_i32()?;
            let player_id = pkt.read_i32()?;
            Ok(BattleEvent::LoadProgress {
                progress,
                zone_id,
                player_id,
            })
        }
        tank_cmd::START_GAME => {
            let count = pkt.read_i32()?.max(0) as usize;
            let mut fighters = Vec::with_capacity(count);
            for _ in 0..count {
                let living_id = pkt.read_i32()?;
                let x = pkt.read_i32()?;
                let y = pkt.read_i32()?;
                let direction = pkt.read_i32()?;
                let blood = pkt.read_i32()?;
                let max_blood = pkt.read_i32()?;
                let team = pkt.read_i32()?;
                let _refinery = pkt.read_i32()?;
                let _fifty = pkt.read_i32()?;
                let dander = pkt.read_i32()?;
                let buff_cnt = pkt.read_i32()?.max(0) as usize;
                for _ in 0..buff_cnt {
                    let _ = pkt.read_i32()?;
                    let _ = pkt.read_i32()?;
                }
                let _zero = pkt.read_i32()?;
                let _frost = pkt.read_bool()?;
                let _hide = pkt.read_bool()?;
                let _no_hole = pkt.read_bool()?;
                let _false = pkt.read_bool()?;
                let _zero2 = pkt.read_i32()?;
                fighters.push(FighterStart {
                    living_id,
                    x,
                    y,
                    direction,
                    blood,
                    max_blood,
                    team,
                    dander,
                });
            }
            Ok(BattleEvent::StartGame { fighters })
        }
        tank_cmd::TURN => {
            let active_living_id = pkt.param1;
            let wind_pos = pkt.read_bool()?;
            let v1 = pkt.read_u8()?;
            let v2 = pkt.read_u8()?;
            let v3 = pkt.read_u8()?;
            let wind = decode_wind(wind_pos, v1, v2, v3);
            let _is_hide = pkt.read_bool()?;
            let turn_time = pkt.read_i32()?;
            let box_cnt = pkt.read_i32()?.max(0) as usize;
            for _ in 0..box_cnt {
                let _ = pkt.read_i32()?;
                let _ = pkt.read_i32()?;
                let _ = pkt.read_i32()?;
                let _ = pkt.read_i32()?;
            }
            let player_cnt = pkt.read_i32()?.max(0) as usize;
            let mut players = Vec::with_capacity(player_cnt);
            for _ in 0..player_cnt {
                let living_id = pkt.read_i32()?;
                let is_living = pkt.read_bool()?;
                let x = pkt.read_i32()?;
                let y = pkt.read_i32()?;
                let blood = pkt.read_i32()?;
                let _no_hole = pkt.read_bool()?;
                let energy = pkt.read_i32()?;
                let _psychic = pkt.read_i32()?;
                let dander = pkt.read_i32()?;
                let _pet_max_mp = pkt.read_i32()?;
                let _pet_mp = pkt.read_i32()?;
                let _shoot_count = pkt.read_i32()?;
                let _fly_count = pkt.read_i32()?;
                players.push(TurnPlayerState {
                    living_id,
                    is_living,
                    x,
                    y,
                    blood,
                    energy,
                    dander,
                });
            }
            let turn_index = pkt.read_i32()?;
            Ok(BattleEvent::NextTurn {
                active_living_id,
                wind,
                turn_time,
                turn_index,
                players,
            })
        }
        tank_cmd::MOVESTART => {
            let living_id = pkt.param1;
            let _recording = pkt.read_bool()?;
            let move_type = pkt.read_u8()?;
            let x = pkt.read_i32()?;
            let y = pkt.read_i32()?;
            let dir = pkt.read_u8()?;
            let is_living = pkt.read_bool()?;
            Ok(BattleEvent::PlayerMove {
                living_id,
                move_type,
                x,
                y,
                dir,
                is_living,
            })
        }
        tank_cmd::FIRE => {
            let shooter_living_id = pkt.param1;
            let wind_raw = pkt.read_i32()?;
            let _wind_pos = pkt.read_bool()?;
            let _v1 = pkt.read_u8()?;
            let _v2 = pkt.read_u8()?;
            let _v3 = pkt.read_u8()?;
            let wind = (wind_raw as f32) / 10.0;
            let bomb_count = pkt.read_i32()?.max(0) as usize;
            let mut bombs = Vec::with_capacity(bomb_count);
            for _ in 0..bomb_count {
                let _bc = pkt.read_i32()?;
                let _sc = pkt.read_i32()?;
                let dig_map = pkt.read_bool()?;
                let bomb_id = pkt.read_i32()?;
                let x = pkt.read_i32()?;
                let y = pkt.read_i32()?;
                let vx = pkt.read_i32()?;
                let vy = pkt.read_i32()?;
                let ball_id = pkt.read_i32()?;
                let _particle = pkt.read_utf()?;
                let radii_scaled = pkt.read_i32()?;
                let _power_scaled = pkt.read_i32()?;
                let action_cnt = pkt.read_i32()?.max(0) as usize;
                let mut actions = Vec::with_capacity(action_cnt);
                for _ in 0..action_cnt {
                    actions.push(BombAction {
                        time_ms: pkt.read_i32()?,
                        kind: pkt.read_i32()?,
                        p1: pkt.read_i32()?,
                        p2: pkt.read_i32()?,
                        p3: pkt.read_i32()?,
                        p4: pkt.read_i32()?,
                    });
                }
                bombs.push(BombFlight {
                    bomb_id,
                    dig_map,
                    x,
                    y,
                    vx,
                    vy,
                    ball_id,
                    radii: (radii_scaled * 4) / 1000,
                    actions,
                });
            }
            Ok(BattleEvent::Fire {
                shooter_living_id,
                wind,
                bombs,
            })
        }
        tank_cmd::DIRECTION => {
            let living_id = pkt.param1;
            let direction = pkt.read_i32()?;
            Ok(BattleEvent::Direction {
                living_id,
                direction,
            })
        }
        tank_cmd::DANDER => {
            let living_id = pkt.param1;
            let dander = pkt.read_i32()?;
            Ok(BattleEvent::Dander { living_id, dander })
        }
        tank_cmd::HEALTH => {
            let living_id = pkt.param1;
            let kind = pkt.read_u8()?;
            let blood = pkt.read_i32()?;
            let delta = pkt.read_i32()?;
            Ok(BattleEvent::Health {
                living_id,
                kind,
                blood,
                delta,
            })
        }
        tank_cmd::ADD_LIVING => {
            let kind = pkt.read_u8()?;
            let living_id = pkt.read_i32()?;
            let name = pkt.read_utf()?;
            let model_id = pkt.read_utf()?;
            let _action = pkt.read_utf()?;
            let x = pkt.read_i32()?;
            let y = pkt.read_i32()?;
            let blood = pkt.read_i32()?;
            let max_blood = pkt.read_i32()?;
            let team = pkt.read_i32()?;
            let dir_byte = pkt.read_u8()? as i8;
            Ok(BattleEvent::AddLiving {
                living_id,
                kind,
                name,
                model_id,
                x,
                y,
                blood,
                max_blood,
                team,
                direction: if dir_byte >= 0 { 1 } else { -1 },
            })
        }
        tank_cmd::LIVING_MOVETO => {
            let living_id = pkt.param1;
            let _from_x = pkt.read_i32()?;
            let _from_y = pkt.read_i32()?;
            let to_x = pkt.read_i32()?;
            let to_y = pkt.read_i32()?;
            Ok(BattleEvent::LivingMoveTo {
                living_id,
                to_x,
                to_y,
            })
        }
        tank_cmd::LIVING_SAY => {
            let living_id = pkt.param1;
            let message = pkt.read_utf()?;
            Ok(BattleEvent::LivingSay { living_id, message })
        }
        tank_cmd::GAME_MISSION_INFO => {
            let id = pkt.read_i32()?;
            let name = pkt.read_utf()?;
            let _success = pkt.read_utf()?;
            let _failure = pkt.read_utf()?;
            let description = pkt.read_utf()?;
            let title = pkt.read_utf()?;
            let total_missions = pkt.read_i32()?;
            let session_id = pkt.read_i32()?;
            let total_turn = pkt.read_i32()?;
            let total_count = pkt.read_i32()?;
            Ok(BattleEvent::MissionInfo {
                id,
                name,
                description,
                title,
                total_missions,
                session_id,
                total_turn,
                total_count,
            })
        }
        tank_cmd::GAME_MISSION_PREPARE => Ok(BattleEvent::MissionPrepare),
        tank_cmd::GAME_MISSION_OVER | tank_cmd::GAME_ALL_MISSION_OVER => {
            Ok(BattleEvent::MissionOver)
        }
        tank_cmd::TAKE_CARD => {
            let is_auto = pkt.read_bool()?;
            let index = pkt.read_u8()?;
            let template_id = pkt.read_i32()?;
            let count = pkt.read_i32()?;
            Ok(BattleEvent::TakeCard {
                is_auto,
                index,
                template_id,
                count,
            })
        }
        tank_cmd::GAME_OVER => {
            let mut results = Vec::new();
            if pkt.remaining() >= 4 {
                let count = pkt.read_i32()?.max(0) as usize;
                for _ in 0..count {
                    if pkt.remaining() < 105 {
                        break;
                    }
                    let living_id = pkt.read_i32()?;
                    let is_win = pkt.read_bool()?;
                    let grade = pkt.read_i32()?;
                    let gp = pkt.read_i32()?;
                    let total_kill = pkt.read_i32()?;
                    for _ in 0..13 {
                        let _ = pkt.read_i32()?;
                    }
                    let gain_gp = pkt.read_i32()?;
                    for _ in 0..7 {
                        let _ = pkt.read_i32()?;
                    }
                    let gain_offer = pkt.read_i32()?;
                    let can_take_out = pkt.read_i32()?;
                    results.push(PlayerBattleResult {
                        living_id,
                        is_win,
                        grade,
                        gp,
                        total_kill,
                        gain_gp,
                        gain_offer,
                        can_take_out,
                    });
                }
            }
            Ok(BattleEvent::GameOver { results })
        }
        other => Ok(BattleEvent::Other(other)),
    }
}
