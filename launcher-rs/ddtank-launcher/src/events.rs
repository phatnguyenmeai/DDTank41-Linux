use crate::portal::LaunchSession;
use ruffle_core::events::PlayerNotification;
use ruffle_core::swf::HeaderExt;

/// A `Player`-bound async future runnable scheduled onto the winit event loop.
pub struct PlayerRunnable(pub async_task::Runnable<i64>);

impl std::fmt::Debug for PlayerRunnable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PlayerRunnable(..)")
    }
}

/// Custom user events delivered to the winit event loop.
#[derive(Debug)]
pub enum LauncherEvent {
    /// Poll a `ruffle_core` async task on the main thread.
    TaskPoll(PlayerRunnable),
    /// Notification emitted by `ruffle_core::Player` (IME, etc.).
    PlayerNotification(PlayerNotification),
    /// Root SWF metadata (`Loading.swf`) has been parsed.
    OnMetadata(HeaderExt),
    /// Portal login succeeded; launch `ruffle_core` with this session.
    LoginSucceeded(LaunchSession),
    /// Portal login failed with a human-readable message.
    LoginFailed(String),
    /// Quick registration completed (`created = true` if newly registered, `false` if already existed).
    RegisterSucceeded { created: bool, username: String },
    /// Quick registration failed.
    RegisterFailed(String),
    /// Enter borderless fullscreen.
    EnterFullScreen,
    /// Exit fullscreen.
    ExitFullScreen,
    /// Quit launcher.
    ExitRequested,
    /// Root SWF download failed inside Ruffle.
    SwfLoadFailed(String),
    /// The SWF requested returning to login (e.g. server disconnect / duplicate login / `game_interruption`).
    GameDisconnected(String),
}
