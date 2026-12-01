use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::{Datelike, Timelike, Utc};
use rand::Rng;
use rsa::{BigUint, Pkcs1v15Encrypt, RsaPublicKey};

use crate::codes::code;
use crate::packet::{PackageIn, PackageOut, PacketDateTime};
use crate::ProtoError;

/// Client build version sent in `LOGIN` (`ddt/Version.as`).
pub const CLIENT_VERSION: i32 = 5498628;

/// RSA public key modulus (Base64) from `Source Flash/src/ddt/DDT.as`.
pub const RSA_MODULUS_B64: &str = "zRSdzFcnZjOCxDMkWUbuRgiOZIQlk7frZMhElQ0a7VqZI9VgU3+lwo0ghZLU3Gg63kOY2UyJ5vFpQdwJUQydsF337ZAUJz4rwGRt/MNL70wm71nGfmdPv4ING+DyJ3ZxFawwE1zSMjMOqQtY4IV8his/HlgXuUfIHVDK87nMNLc=";

/// RSA public key exponent (Base64, 65537) from `Source Flash/src/ddt/DDT.as`.
pub const RSA_EXPONENT_B64: &str = "AQAB";

/// Constructs the server's RSA public key for encrypting the login handshake.
pub fn server_rsa_public_key() -> Result<RsaPublicKey, ProtoError> {
    let n_bytes = BASE64
        .decode(RSA_MODULUS_B64)
        .map_err(|e| ProtoError::Crypto(e.to_string()))?;
    let e_bytes = BASE64
        .decode(RSA_EXPONENT_B64)
        .map_err(|e| ProtoError::Crypto(e.to_string()))?;
    let n = BigUint::from_bytes_be(&n_bytes);
    let e = BigUint::from_bytes_be(&e_bytes);
    RsaPublicKey::new(n, e).map_err(|err| ProtoError::Crypto(err.to_string()))
}

/// Builds the `LOGIN` packet and returns `(packet, new_session_key)`.
///
/// The caller must send `packet` encrypted with the default key, and immediately switch
/// its `CipherState` to `new_session_key` for all subsequent sends and receives.
pub fn build_login_packet(
    account: &str,
    one_time_key: &str,
) -> Result<(PackageOut, [u8; 8]), ProtoError> {
    let mut rng = rand::thread_rng();
    let mut session_key = [0u8; 8];
    for b in &mut session_key {
        *b = rng.gen_range(1..=255);
    }

    let now = Utc::now();
    let mut plain = Vec::with_capacity(15 + account.len() + 1 + one_time_key.len());
    plain.extend_from_slice(&(now.year() as u16).to_be_bytes());
    plain.push(now.month() as u8);
    plain.push(now.day() as u8);
    plain.push(now.hour() as u8);
    plain.push(now.minute() as u8);
    plain.push(now.second() as u8);
    plain.extend_from_slice(&session_key);
    plain.extend_from_slice(account.as_bytes());
    plain.push(b',');
    plain.extend_from_slice(one_time_key.as_bytes());

    let pub_key = server_rsa_public_key()?;
    let encrypted = pub_key
        .encrypt(&mut rng, Pkcs1v15Encrypt, &plain)
        .map_err(|e| ProtoError::Crypto(e.to_string()))?;

    let mut pkt = PackageOut::new(code::LOGIN);
    pkt.write_i32(CLIENT_VERSION);
    pkt.write_i32(0); // desktopType (server rejects 69)
    pkt.write_bytes(&encrypted);
    Ok((pkt, session_key))
}

/// Builds the Base64 RSA-encrypted `p` parameter for `Request/Login.ashx`.
///
/// Format expected by `Tank.Request/Login.ashx.cs`:
/// 7-byte UTC timestamp + UTF-8 `"{account},{old_key},{new_key},{nickname}"`.
pub fn build_http_login_param(
    account: &str,
    old_key: &str,
    new_key: &str,
    nickname: &str,
) -> Result<String, ProtoError> {
    let mut rng = rand::thread_rng();
    let now = Utc::now();
    let payload = format!("{account},{old_key},{new_key},{nickname}");
    let mut plain = Vec::with_capacity(7 + payload.len());
    plain.extend_from_slice(&(now.year() as u16).to_be_bytes());
    plain.push(now.month() as u8);
    plain.push(now.day() as u8);
    plain.push(now.hour() as u8);
    plain.push(now.minute() as u8);
    plain.push(now.second() as u8);
    plain.extend_from_slice(payload.as_bytes());

    let pub_key = server_rsa_public_key()?;
    let encrypted = pub_key
        .encrypt(&mut rng, Pkcs1v15Encrypt, &plain)
        .map_err(|e| ProtoError::Crypto(e.to_string()))?;
    Ok(BASE64.encode(encrypted))
}

/// Parsed summary of the server's `LOGIN` success packet (`ServerManager.__onLoginComplete`).
#[derive(Debug, Clone)]
pub struct LoginSummary {
    pub zone_id: i32,
    pub attack: i32,
    pub defence: i32,
    pub agility: i32,
    pub luck: i32,
    pub gp: i32,
    pub repute: i32,
    pub gold: i32,
    pub money: i32,
    pub medal: i32,
    pub score: i32,
    pub fight_power: i32,
    pub vip_type: u8,
    pub vip_level: i32,
    pub system_date: PacketDateTime,
    pub sex: bool,
    pub style: String,
    pub colors: String,
    pub skin: String,
    pub consortia_id: i32,
    pub consortia_name: String,
}

/// Parses the leading player stats from a `LOGIN` (`code = 1`) response packet.
pub fn parse_login_response(pkt: &mut PackageIn) -> Result<Result<LoginSummary, String>, ProtoError> {
    let status = pkt.read_u8()?;
    if status != 0 {
        let msg = pkt.read_utf().unwrap_or_else(|_| format!("status={status}"));
        return Ok(Err(msg));
    }

    let zone_id = pkt.read_i32()?;
    let attack = pkt.read_i32()?;
    let defence = pkt.read_i32()?;
    let agility = pkt.read_i32()?;
    let luck = pkt.read_i32()?;
    let gp = pkt.read_i32()?;
    let repute = pkt.read_i32()?;
    let gold = pkt.read_i32()?;
    let money = pkt.read_i32()?;
    let medal = pkt.read_i32()?;
    let score = pkt.read_i32()?;
    let _hide = pkt.read_i32()?;
    let fight_power = pkt.read_i32()?;
    let _apprenticeship_state = pkt.read_i32()?;
    let _master_id = pkt.read_i32()?;
    let _master_or_apprentices = pkt.read_utf()?;
    let _graduates_count = pkt.read_i32()?;
    let _honour_of_master = pkt.read_utf()?;
    let _freezes_date = pkt.read_date()?;
    let vip_type = pkt.read_u8()?;
    let vip_level = pkt.read_i32()?;
    let _vip_exp = pkt.read_i32()?;
    let _vip_expire_day = pkt.read_date()?;
    let _last_date = pkt.read_date()?;
    let _vip_next_days = pkt.read_i32()?;
    let system_date = pkt.read_date()?;
    let _can_take_vip_reward = pkt.read_bool()?;
    let _option_on_off = pkt.read_i32()?;
    let _achievement_point = pkt.read_i32()?;
    let _honor = pkt.read_utf()?;
    let _honor_id = pkt.read_i32()?;
    let _total_game_time = pkt.read_i32()?;
    let sex = pkt.read_bool()?;
    let style_colors = pkt.read_utf()?;
    let (style, colors) = match style_colors.split_once('&') {
        Some((s, c)) => (s.to_string(), c.to_string()),
        None => (style_colors, String::new()),
    };
    let skin = pkt.read_utf()?;
    let consortia_id = pkt.read_i32()?;
    let consortia_name = pkt.read_utf()?;

    Ok(Ok(LoginSummary {
        zone_id,
        attack,
        defence,
        agility,
        luck,
        gp,
        repute,
        gold,
        money,
        medal,
        score,
        fight_power,
        vip_type,
        vip_level,
        system_date,
        sex,
        style,
        colors,
        skin,
        consortia_id,
        consortia_name,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsa_key_parses_and_encrypts_login() {
        let (pkt, key) = build_login_packet("testuser", "00000000-0000-0000-0000-000000000000").unwrap();
        assert_eq!(pkt.code, code::LOGIN);
        assert!(key.iter().all(|&b| b > 0));
        let raw = pkt.pack().unwrap();
        // 20 header + 4 version + 4 desktopType + 128 RSA-1024 ciphertext = 156 bytes
        assert_eq!(raw.len(), 156);
    }
}
