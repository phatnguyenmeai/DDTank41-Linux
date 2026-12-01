mod app;
mod config;
mod events;
mod external;
mod gui;
mod input;
mod movie_view;
mod navigator;
mod player;
mod portal;
mod socket;
mod ui_backend;

use crate::app::{LauncherApp, StartupOptions};
use crate::config::{LauncherConfig, TransportMode};
use clap::Parser;
use tracing_subscriber::EnvFilter;

/// Native Rust desktop launcher for DDTank 4.1 (Gunny) embedding `ruffle_core`.
#[derive(Debug, Parser)]
#[command(name = "ddtank-launcher", version, about)]
struct Cli {
    /// Tank.Web portal URL (e.g. http://127.0.0.1:16200 or https://game.example.com).
    #[arg(long)]
    server: Option<String>,

    /// Username to pre-fill (or auto-login with --auto-login).
    #[arg(long)]
    user: Option<String>,

    /// Password to pre-fill (or auto-login with --auto-login).
    #[arg(long)]
    password: Option<String>,

    /// Immediately log in on startup using --user and --password.
    #[arg(long)]
    auto_login: bool,

    /// Bypass login screen and directly open a `Loading.swf?...` URL.
    #[arg(long)]
    swf_url: Option<String>,

    /// Game socket transport: auto (TCP -> WS /socket/{port}), tcp, or ws.
    #[arg(long, value_enum)]
    transport: Option<TransportMode>,

    /// Initial master volume (0-100).
    #[arg(long)]
    volume: Option<u8>,

    /// Start in borderless fullscreen mode.
    #[arg(long)]
    fullscreen: bool,

    /// Show Ruffle's built-in AVM2 / display-list debug overlay.
    #[arg(long)]
    debug_ui: bool,
}

fn main() -> anyhow::Result<()> {
    // Install rustls ring crypto provider once for both reqwest (ruffle_frontend_utils + portal)
    // and tokio-tungstenite WebSocket TLS connections.
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,wgpu=warn,naga=warn")),
        )
        .init();

    let cli = Cli::parse();
    let mut config = LauncherConfig::load();

    if let Some(server) = cli.server {
        config.server_url = server;
    }
    if let Some(user) = cli.user {
        config.last_username = user;
    }
    if let Some(transport) = cli.transport {
        config.transport = transport;
    }
    if let Some(vol) = cli.volume {
        config.volume = (vol.min(100) as f32) / 100.0;
        config.muted = vol == 0;
    }

    let startup = StartupOptions {
        config,
        password: cli.password.unwrap_or_default(),
        auto_login: cli.auto_login,
        direct_swf_url: cli.swf_url,
        start_fullscreen: cli.fullscreen,
        show_debug_ui: cli.debug_ui,
    };

    LauncherApp::run(startup)
}
