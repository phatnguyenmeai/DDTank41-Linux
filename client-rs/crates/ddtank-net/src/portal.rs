use ddtank_proto::build_http_login_param;
use quick_xml::events::Event;
use quick_xml::Reader;
use reqwest::Client;
use url::Url;

use crate::NetError;

/// One-time credentials returned by `LoginGame.aspx`.
#[derive(Debug, Clone)]
pub struct GameSession {
    pub user: String,
    pub key: String,
}

/// Character/session info returned by `Request/Login.ashx`.
#[derive(Debug, Clone)]
pub struct HttpLoginInfo {
    pub player_id: i32,
    pub is_first: bool,
    pub nickname: String,
    /// Password activated in DB for the Road TCP/WS `LOGIN` packet.
    pub road_key: String,
}

/// Mail entry returned by `Request/LoadUserMail.ashx`.
#[derive(Debug, Clone)]
pub struct MailEntry {
    pub id: i32,
    pub title: String,
    pub content: String,
    pub sender: String,
    pub send_time: String,
    pub gold: i32,
    pub money: i32,
    pub has_annex: bool,
    pub is_read: bool,
}

/// Game server entry from `Request/ServerList.ashx`.
#[derive(Debug, Clone)]
pub struct ServerEntry {
    pub id: i32,
    pub name: String,
    /// Raw IP reported by the server (often internal/127.0.0.1 in Docker).
    pub reported_ip: String,
    /// Actual TCP port (already decoded with `+ 69`).
    pub port: u16,
    pub state: i32,
    pub online: i32,
}

/// HTTP portal client talking to `Tank.Web` (port 16200 / HTTPS domain).
#[derive(Debug, Clone)]
pub struct PortalClient {
    base_url: Url,
    http: Client,
}

impl PortalClient {
    pub fn new(server_url: &str) -> Result<Self, NetError> {
        let normalized = if server_url.contains("://") {
            server_url.to_string()
        } else {
            format!("http://{server_url}")
        };
        let mut base_url = Url::parse(&normalized).map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        if !base_url.path().ends_with('/') {
            let p = format!("{}/", base_url.path());
            base_url.set_path(&p);
        }
        let http = Client::builder()
            .cookie_store(true)
            .build()
            .map_err(|e| NetError::Http(e.to_string()))?;
        Ok(Self { base_url, http })
    }

    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Hostname from the user-entered server URL (used to override internal Docker IPs).
    pub fn host(&self) -> Result<String, NetError> {
        self.base_url
            .host_str()
            .map(|s| s.to_string())
            .ok_or_else(|| NetError::InvalidUrl("missing host".into()))
    }

    /// WebSocket proxy URL for a given game server port (`/socket/{port}`).
    pub fn ws_socket_url(&self, port: u16) -> Result<String, NetError> {
        let mut u = self
            .base_url
            .join(&format!("socket/{port}"))
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let ws_scheme = match u.scheme() {
            "https" => "wss",
            _ => "ws",
        };
        let _ = u.set_scheme(ws_scheme);
        Ok(u.to_string())
    }

    /// Calls `auth/register.ashx` ("Đăng ký nhanh"). Returns `Ok(true)` if created, `Ok(false)` if already exists.
    pub async fn register(&self, username: &str, password: &str) -> Result<bool, NetError> {
        let url = self
            .base_url
            .join("auth/register.ashx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let text = self
            .http
            .post(url)
            .form(&[("username", username), ("password", password)])
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;
        let trimmed = text.trim();
        match trimmed {
            "ok" => Ok(true),
            "exit" => Ok(false),
            other => Err(NetError::PortalRejected(other.to_string())),
        }
    }

    /// Logs in via `checkuser.ashx` + `LoginGame.aspx` and returns the one-time `(user, key)`.
    pub async fn login(&self, username: &str, password: &str) -> Result<GameSession, NetError> {
        let check_url = self
            .base_url
            .join("checkuser.ashx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let password_md5 = format!("{:x}", md5::compute(password.as_bytes()));
        let check_resp = self
            .http
            .post(check_url)
            .form(&[("username", username), ("password", password_md5.as_str())])
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;
        if check_resp.trim() != "ok" {
            return Err(NetError::PortalRejected(check_resp.trim().to_string()));
        }

        let login_game_url = self
            .base_url
            .join("LoginGame.aspx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let play_url_str = self
            .http
            .get(login_game_url)
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;

        let parsed = self
            .base_url
            .join(play_url_str.trim())
            .map_err(|e| NetError::PortalRejected(format!("unexpected LoginGame response '{play_url_str}': {e}")))?;

        let mut user = None;
        let mut key = None;
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "user" => user = Some(v.into_owned()),
                "key" => key = Some(v.into_owned()),
                _ => {}
            }
        }
        match (user, key) {
            (Some(u), Some(k)) => Ok(GameSession { user: u, key: k }),
            _ => Err(NetError::PortalRejected(format!(
                "missing user/key in LoginGame response: {play_url_str}"
            ))),
        }
    }

    /// Creates a character for a brand-new account via `Request/VisualizeRegister.ashx`.
    pub async fn create_character(
        &self,
        session: &GameSession,
        nickname: &str,
        male: bool,
        old_player: bool,
    ) -> Result<(), NetError> {
        let url = self
            .base_url
            .join("Request/VisualizeRegister.ashx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let sex_str = if male { "true" } else { "false" };
        let old_str = if old_player { "true" } else { "false" };
        let xml = self
            .http
            .post(url)
            .form(&[
                ("Name", session.user.as_str()),
                ("Pass", session.key.as_str()),
                ("NickName", nickname),
                ("Sex", sex_str),
                ("OldPlayer", old_str),
            ])
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;

        let (ok, msg) = parse_result_xml(&xml)?;
        if ok {
            Ok(())
        } else {
            Err(NetError::PortalRejected(msg))
        }
    }

    /// Calls `Request/Login.ashx` to activate `road_key` for Road login and check if the account
    /// needs character creation (`is_first` or rejected with no character).
    pub async fn request_login(
        &self,
        session: &GameSession,
        road_key: &str,
        nickname: &str,
    ) -> Result<Option<HttpLoginInfo>, NetError> {
        let p = build_http_login_param(&session.user, &session.key, road_key, nickname)?;
        let url = self
            .base_url
            .join("Request/Login.ashx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let xml = self
            .http
            .post(url)
            .form(&[("p", p.as_str())])
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;

        parse_http_login_xml(&xml, road_key)
    }

    /// Fetches available Road servers from `Request/ServerList.ashx`.
    pub async fn server_list(&self) -> Result<Vec<ServerEntry>, NetError> {
        let url = self
            .base_url
            .join("Request/ServerList.ashx")
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let xml = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;

        parse_server_list_xml(&xml)
    }

    /// Fetches the player's inbox from `Request/LoadUserMail.ashx?selfid={player_id}`
    /// (automatically decompressing zlib responses).
    pub async fn load_user_mail(&self, player_id: i32) -> Result<Vec<MailEntry>, NetError> {
        use std::io::Read;
        let url = self
            .base_url
            .join(&format!("Request/LoadUserMail.ashx?selfid={player_id}"))
            .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
        let raw = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?
            .bytes()
            .await
            .map_err(|e| NetError::Http(e.to_string()))?;

        let mut dec = flate2::read::ZlibDecoder::new(raw.as_ref());
        let mut buf = Vec::new();
        let xml = if dec.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
            String::from_utf8_lossy(&buf).into_owned()
        } else {
            String::from_utf8_lossy(&raw).into_owned()
        };

        parse_mail_list_xml(&xml)
    }
}

fn parse_result_xml(xml: &str) -> Result<(bool, String), NetError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Result" => {
                let mut value = false;
                let mut message = String::new();
                for attr in e.attributes().flatten() {
                    let k = attr.key.as_ref();
                    let v = attr.unescape_value().unwrap_or_default();
                    if k == b"value" {
                        value = v.eq_ignore_ascii_case("true");
                    } else if k == b"message" {
                        message = v.into_owned();
                    }
                }
                return Ok((value, message));
            }
            Ok(Event::Eof) => return Err(NetError::Xml("missing <Result> element".into())),
            Err(e) => return Err(NetError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
}

fn parse_server_list_xml(xml: &str) -> Result<Vec<ServerEntry>, NetError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut servers = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut id = 0;
                let mut name = String::new();
                let mut ip = String::new();
                let mut raw_port: i32 = 0;
                let mut state = 0;
                let mut online = 0;
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => id = v.parse().unwrap_or(0),
                        b"Name" => name = v.into_owned(),
                        b"IP" => ip = v.into_owned(),
                        b"Port" => raw_port = v.parse().unwrap_or(0),
                        b"State" => state = v.parse().unwrap_or(0),
                        b"Online" => online = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                servers.push(ServerEntry {
                    id,
                    name,
                    reported_ip: ip,
                    port: (raw_port + 69) as u16,
                    state,
                    online,
                });
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(NetError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(servers)
}

fn parse_http_login_xml(xml: &str, road_key: &str) -> Result<Option<HttpLoginInfo>, NetError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut ok = false;
    let mut item: Option<HttpLoginInfo> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Result" => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == b"value" {
                        ok = attr
                            .unescape_value()
                            .unwrap_or_default()
                            .eq_ignore_ascii_case("true");
                    }
                }
            }
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut player_id = 0;
                let mut is_first = false;
                let mut nickname = String::new();
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => player_id = v.parse().unwrap_or(0),
                        b"IsFirst" => is_first = v == "1" || v.eq_ignore_ascii_case("true"),
                        b"NickName" => nickname = v.into_owned(),
                        _ => {}
                    }
                }
                item = Some(HttpLoginInfo {
                    player_id,
                    is_first,
                    nickname,
                    road_key: road_key.to_string(),
                });
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(NetError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    if ok {
        Ok(item)
    } else {
        Ok(None)
    }
}

fn parse_mail_list_xml(xml: &str) -> Result<Vec<MailEntry>, NetError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"Item" => {
                let mut m = MailEntry {
                    id: 0,
                    title: String::new(),
                    content: String::new(),
                    sender: String::new(),
                    send_time: String::new(),
                    gold: 0,
                    money: 0,
                    has_annex: false,
                    is_read: false,
                };
                for attr in e.attributes().flatten() {
                    let v = attr.unescape_value().unwrap_or_default();
                    match attr.key.as_ref() {
                        b"ID" => m.id = v.parse().unwrap_or(0),
                        b"Title" => m.title = v.into_owned(),
                        b"Content" => m.content = v.into_owned(),
                        b"Sender" => m.sender = v.into_owned(),
                        b"SendTime" => m.send_time = v.into_owned(),
                        b"Gold" => m.gold = v.parse().unwrap_or(0),
                        b"Money" => m.money = v.parse().unwrap_or(0),
                        b"IsRead" => m.is_read = v.eq_ignore_ascii_case("true"),
                        b"Annex1ID" | b"Annex2ID" | b"Annex3ID" | b"Annex4ID" | b"Annex5ID" => {
                            if !v.is_empty() && v != "0" {
                                m.has_annex = true;
                            }
                        }
                        _ => {}
                    }
                }
                if m.id != 0 {
                    out.push(m);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(NetError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}
