use reqwest::Client;
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum PortalError {
    #[error("URL máy chủ không hợp lệ: {0}")]
    InvalidUrl(String),
    #[error("Không kết nối được tới máy chủ: {0}")]
    Http(String),
    #[error("Máy chủ từ chối: {0}")]
    Rejected(String),
}

/// Authenticated session ready to launch inside `ruffle_core`.
#[derive(Debug, Clone)]
pub struct LaunchSession {
    pub portal_base_url: Url,
    pub username: String,
    #[allow(dead_code)]
    pub key: String,
    pub swf_url: Url,
    pub flashvars: Vec<(String, String)>,
    /// Optional `ASP.NET_SessionId=...` cookie captured during portal login.
    pub session_cookie: Option<String>,
}

/// HTTP portal client talking to `Tank.Web` (port 16200 / HTTPS domain) without requiring any server changes.
#[derive(Debug, Clone)]
pub struct PortalClient {
    base_url: Url,
    http: Client,
}

impl PortalClient {
    pub fn new(server_url: &str) -> Result<Self, PortalError> {
        let trimmed = server_url.trim();
        let normalized = if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("http://{trimmed}")
        };
        let mut base_url =
            Url::parse(&normalized).map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        if !base_url.path().ends_with('/') {
            let p = format!("{}/", base_url.path());
            base_url.set_path(&p);
        }

        let http = Client::builder()
            .cookie_store(true)
            .user_agent("DDTank-Launcher/0.1 (Ruffle)")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| PortalError::Http(e.to_string()))?;

        Ok(Self { base_url, http })
    }

    #[allow(dead_code)]
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Calls `auth/register.ashx` ("Đăng ký nhanh").
    /// Returns `Ok(true)` if newly created, `Ok(false)` if account already exists.
    pub async fn register(&self, username: &str, password: &str) -> Result<bool, PortalError> {
        let url = self
            .base_url
            .join("auth/register.ashx")
            .map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        let text = self
            .http
            .post(url)
            .form(&[("username", username), ("password", password)])
            .send()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?;

        match text.trim() {
            "ok" => Ok(true),
            "exit" => Ok(false),
            other => Err(PortalError::Rejected(other.to_string())),
        }
    }

    /// Logs in via `checkuser.ashx` + `LoginGame.aspx` and builds the exact `Loading.swf` launch URL
    /// that `Tank.Web/LegacyPages/PlayGamePage.cs` produces.
    pub async fn login(&self, username: &str, password: &str) -> Result<LaunchSession, PortalError> {
        let check_url = self
            .base_url
            .join("checkuser.ashx")
            .map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        let password_md5 = format!("{:x}", md5::compute(password.as_bytes()));
        let check_response = self
            .http
            .post(check_url)
            .form(&[("username", username), ("password", password_md5.as_str())])
            .send()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?;

        let session_cookie = check_response
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|s| s.split(';').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("; ");
        let session_cookie = if session_cookie.is_empty() {
            None
        } else {
            Some(session_cookie)
        };

        let check_resp = check_response
            .text()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?;

        if check_resp.trim() != "ok" {
            return Err(PortalError::Rejected(match check_resp.trim() {
                "" => "Sai tài khoản hoặc mật khẩu".to_string(),
                other => other.to_string(),
            }));
        }

        let login_game_url = self
            .base_url
            .join("LoginGame.aspx")
            .map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        let play_url_str = self
            .http
            .get(login_game_url)
            .send()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?
            .text()
            .await
            .map_err(|e| PortalError::Http(e.to_string()))?;

        let parsed = self.base_url.join(play_url_str.trim()).map_err(|e| {
            PortalError::Rejected(format!("Phản hồi LoginGame.aspx không hợp lệ '{play_url_str}': {e}"))
        })?;

        let mut user = None;
        let mut key = None;
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "user" => user = Some(v.into_owned()),
                "key" => key = Some(v.into_owned()),
                _ => {}
            }
        }

        let (user, key) = match (user, key) {
            (Some(u), Some(k)) => (u, k),
            _ => {
                return Err(PortalError::Rejected(format!(
                    "Không tìm thấy user/key từ LoginGame.aspx: {play_url_str}"
                )));
            }
        };

        let config_url = self
            .base_url
            .join("flash/config.xml")
            .map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        let swf_base = self
            .base_url
            .join("flash/Loading.swf")
            .map_err(|e| PortalError::InvalidUrl(e.to_string()))?;

        let swf_url_str = format!(
            "{}?user={}&key={}&config={}",
            swf_base.as_str(),
            urlencoding::encode(&user),
            urlencoding::encode(&key),
            config_url.as_str()
        );
        let swf_url =
            Url::parse(&swf_url_str).map_err(|e| PortalError::InvalidUrl(e.to_string()))?;

        Ok(LaunchSession {
            portal_base_url: self.base_url.clone(),
            username: user,
            key,
            swf_url,
            flashvars: vec![("editby".to_string(), String::new())],
            session_cookie,
        })
    }

    /// Creates a `LaunchSession` directly from a standalone `Loading.swf?...` URL.
    pub fn direct_swf_session(swf_url_str: &str) -> Result<LaunchSession, PortalError> {
        let swf_url =
            Url::parse(swf_url_str.trim()).map_err(|e| PortalError::InvalidUrl(e.to_string()))?;
        let mut portal_base_url = swf_url.clone();
        portal_base_url.set_query(None);
        portal_base_url.set_fragment(None);
        // Strip `/flash/Loading.swf` back to the site root when present.
        if let Some(prefix) = portal_base_url.path().strip_suffix("/flash/Loading.swf") {
            let root = if prefix.is_empty() {
                "/".to_string()
            } else {
                format!("{prefix}/")
            };
            portal_base_url.set_path(&root);
        } else {
            portal_base_url.set_path("/");
        }

        let mut user = "player".to_string();
        let mut key = String::new();
        for (k, v) in swf_url.query_pairs() {
            match k.as_ref() {
                "user" => user = v.into_owned(),
                "key" => key = v.into_owned(),
                _ => {}
            }
        }

        Ok(LaunchSession {
            portal_base_url,
            username: user,
            key,
            swf_url,
            flashvars: vec![("editby".to_string(), String::new())],
            session_cookie: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn portal_client_normalizes_url_without_scheme() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = PortalClient::new("127.0.0.1:16200").unwrap();
        assert_eq!(client.base_url().as_str(), "http://127.0.0.1:16200/");
    }

    #[test]
    fn direct_swf_session_derives_portal_root() {
        let session = PortalClient::direct_swf_session(
            "http://127.0.0.1:16200/flash/Loading.swf?user=alice&key=ABC123&config=http://127.0.0.1:16200/flash/config.xml",
        )
        .unwrap();
        assert_eq!(session.portal_base_url.as_str(), "http://127.0.0.1:16200/");
        assert_eq!(session.username, "alice");
        assert_eq!(session.key, "ABC123");
    }

    #[tokio::test]
    async fn login_builds_loading_swf_url_from_tank_web_endpoints() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let resp = if req.starts_with("POST /checkuser.ashx") {
                    "HTTP/1.1 200 OK\r\nSet-Cookie: ASP.NET_SessionId=test123; Path=/\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                } else if req.starts_with("GET /LoginGame.aspx") {
                    assert!(req.contains("ASP.NET_SessionId=test123"));
                    "HTTP/1.1 200 OK\r\nContent-Length: 35\r\nConnection: close\r\n\r\nplaygame.aspx?user=gunner&key=KEY99"
                } else {
                    panic!("unexpected HTTP request: {req}");
                };
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let portal = PortalClient::new(&format!("http://127.0.0.1:{port}")).unwrap();
        let session = portal.login("gunner", "secret").await.unwrap();
        assert_eq!(session.username, "gunner");
        assert_eq!(session.key, "KEY99");
        assert_eq!(
            session.session_cookie.as_deref(),
            Some("ASP.NET_SessionId=test123")
        );
        assert_eq!(
            session.swf_url.as_str(),
            format!(
                "http://127.0.0.1:{port}/flash/Loading.swf?user=gunner&key=KEY99&config=http://127.0.0.1:{port}/flash/config.xml"
            )
        );
        server.await.unwrap();
    }
}
