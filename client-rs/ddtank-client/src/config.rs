use std::fs;
use std::path::PathBuf;

use ddtank_net::TransportMode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedTransport {
    Auto,
    Tcp,
    WebSocket,
}

impl From<SavedTransport> for TransportMode {
    fn from(value: SavedTransport) -> Self {
        match value {
            SavedTransport::Auto => TransportMode::Auto,
            SavedTransport::Tcp => TransportMode::Tcp,
            SavedTransport::WebSocket => TransportMode::WebSocket,
        }
    }
}

fn default_bgm_volume() -> f32 {
    0.6
}
fn default_sfx_volume() -> f32 {
    0.8
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub server_url: String,
    pub saved_servers: Vec<String>,
    pub username: String,
    pub transport: SavedTransport,
    #[serde(default = "default_bgm_volume")]
    pub bgm_volume: f32,
    #[serde(default = "default_sfx_volume")]
    pub sfx_volume: f32,
    #[serde(default)]
    pub muted: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            server_url: "http://127.0.0.1:16200".into(),
            saved_servers: vec!["http://127.0.0.1:16200".into()],
            username: String::new(),
            transport: SavedTransport::Auto,
            bgm_volume: default_bgm_volume(),
            sfx_volume: default_sfx_volume(),
            muted: false,
        }
    }
}

impl ClientConfig {
    fn path() -> PathBuf {
        PathBuf::from("ddtank-client.json")
    }

    pub fn load() -> Self {
        fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::path(), json);
        }
    }

    pub fn remember_server(&mut self, url: &str) {
        let trimmed = url.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.server_url = trimmed.clone();
        if !self.saved_servers.iter().any(|s| s == &trimmed) {
            self.saved_servers.insert(0, trimmed);
            self.saved_servers.truncate(10);
        }
        self.save();
    }
}
