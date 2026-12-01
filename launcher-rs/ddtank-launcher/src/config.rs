use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How Flash `Socket` connections are routed to `Road.Service`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum TransportMode {
    /// Try raw TCP (`TCP_NODELAY`) first; if unreachable/blocked, automatically
    /// fall back to Tank.Web's WebSocket proxy (`/socket/{port}` on port 16200).
    Auto,
    /// Connect directly via raw TCP (`TCP_NODELAY`).
    Tcp,
    /// Always route via Tank.Web's WebSocket proxy (`/socket/{port}`).
    #[value(name = "ws", alias = "websocket")]
    WebSocket,
}

impl TransportMode {
    pub fn label(self) -> &'static str {
        match self {
            TransportMode::Auto => "Tự động (TCP → WebSocket)",
            TransportMode::Tcp => "TCP trực tiếp",
            TransportMode::WebSocket => "WebSocket (cổng 16200)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            TransportMode::Auto => "Auto",
            TransportMode::Tcp => "TCP",
            TransportMode::WebSocket => "WS",
        }
    }
}

/// Graphics API preference for `wgpu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsBackendPref {
    /// Prefers DX12 on Windows, Metal on macOS, Vulkan on Linux (with automatic fallback).
    #[default]
    Auto,
    Dx12,
    Vulkan,
    Gl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualityPreset {
    High,
    Medium,
    Low,
}

impl QualityPreset {
    pub fn to_ruffle(self) -> ruffle_render::quality::StageQuality {
        match self {
            QualityPreset::High => ruffle_render::quality::StageQuality::High,
            QualityPreset::Medium => ruffle_render::quality::StageQuality::Medium,
            QualityPreset::Low => ruffle_render::quality::StageQuality::Low,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            QualityPreset::High => "Cao",
            QualityPreset::Medium => "Trung bình",
            QualityPreset::Low => "Thấp",
        }
    }

    pub fn next(self) -> Self {
        match self {
            QualityPreset::High => QualityPreset::Medium,
            QualityPreset::Medium => QualityPreset::Low,
            QualityPreset::Low => QualityPreset::High,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedServer {
    pub name: String,
    pub url: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub server_url: String,
    pub saved_servers: Vec<SavedServer>,
    pub last_username: String,
    pub transport: TransportMode,
    pub volume: f32,
    pub muted: bool,
    pub quality: QualityPreset,
    #[serde(default = "default_true")]
    pub cache_enabled: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            server_url: "http://127.0.0.1:16200".to_string(),
            saved_servers: vec![
                SavedServer {
                    name: "Local Docker (16200)".to_string(),
                    url: "http://127.0.0.1:16200".to_string(),
                },
                SavedServer {
                    name: "Local Dev (8080)".to_string(),
                    url: "http://127.0.0.1:8080".to_string(),
                },
            ],
            last_username: String::new(),
            transport: TransportMode::Auto,
            volume: 0.8,
            muted: false,
            // Medium (2x MSAA) cuts MSAA render-target & filter texture VRAM/RAM in half vs High (4x MSAA)
            // while keeping DDTank's 2D Flash art crisp.
            quality: QualityPreset::Medium,
            cache_enabled: true,
        }
    }
}

impl LauncherConfig {
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ddtank-launcher")
            .join("config.json")
    }

    pub fn storage_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ddtank-launcher")
            .join("shared_objects")
    }

    pub fn cache_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ddtank-launcher")
            .join("cache")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&path, json);
        }
    }

    pub fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume.clamp(0.0, 1.0)
        }
    }

    pub fn remember_server(&mut self, url: &str) {
        let trimmed = url.trim().trim_end_matches('/').to_string();
        if trimmed.is_empty() {
            return;
        }
        if !self
            .saved_servers
            .iter()
            .any(|s| s.url.trim_end_matches('/') == trimmed)
        {
            let name = url::Url::parse(&trimmed)
                .ok()
                .and_then(|u| u.host_str().map(|h| match u.port() {
                    Some(p) => format!("{h}:{p}"),
                    None => h.to_string(),
                }))
                .unwrap_or_else(|| trimmed.clone());
            self.saved_servers.push(SavedServer { name, url: trimmed });
        }
    }
}
