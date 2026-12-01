use crate::events::LauncherEvent;
use ruffle_core::context::UpdateContext;
use ruffle_core::external::{ExternalInterfaceProvider, FsCommandProvider, Value as ExternalValue};
use url::Url;
use winit::event_loop::EventLoopProxy;

/// Provides safe browser JS shims expected by DDTank's `Loading.swf` / `2.png`
/// (`isSafeFlash`, `window.location.href`, `setFlashInfo`, `game_interruption`, etc.).
pub struct LauncherExternalInterfaceProvider {
    pub page_url: Url,
    pub event_loop: Option<EventLoopProxy<LauncherEvent>>,
}

fn is_location_href(code: &str) -> bool {
    matches!(
        code,
        "document.location.href" | "window.location.href" | "top.location.href"
    )
}

impl ExternalInterfaceProvider for LauncherExternalInterfaceProvider {
    fn call_method(
        &self,
        _context: &mut UpdateContext<'_>,
        name: &str,
        args: &[ExternalValue],
    ) -> ExternalValue {
        if let Some(stripped) = name.strip_suffix(".toString")
            && is_location_href(stripped)
        {
            return self.page_url.to_string().into();
        }

        // LeavePageManager.leaveToLoginPath() passes an inline JS redirect function as `name`.
        if name.contains("top.location.href") || name == "WindowReturn" {
            tracing::info!("SWF requested returning to login screen ({name})");
            if let Some(ev_loop) = &self.event_loop {
                let _ = ev_loop.send_event(LauncherEvent::GameDisconnected(
                    "Phiên chơi đã kết thúc. Bạn có thể đăng nhập lại.".to_string(),
                ));
            }
            return ExternalValue::Undefined;
        }

        match name {
            "eval" => {
                if let [ExternalValue::String(code)] = args
                    && is_location_href(code)
                {
                    return ExternalValue::String(self.page_url.to_string());
                }
                tracing::debug!("ExternalInterface eval ignored: {args:?}");
                ExternalValue::Undefined
            }
            // LeavePageManager.forcedToLoginPath(reason) — fired when Road.Service disconnects/kicks player.
            "game_interruption" => {
                let reason = args
                    .get(1)
                    .and_then(|v| match v {
                        ExternalValue::String(s) if !s.trim().is_empty() => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "Đã mất kết nối với máy chủ game.".to_string());
                tracing::warn!("SWF game_interruption: {reason}");
                if let Some(ev_loop) = &self.event_loop {
                    let _ = ev_loop.send_event(LauncherEvent::GameDisconnected(reason));
                }
                ExternalValue::Undefined
            }
            // Tank.Flash/script/isSafeFlash.js
            "isSafeFlash" => ExternalValue::Number(0.0),
            // Tank.Flash/script/dandantang.js & page lifecycle helpers
            "setFlashInfo" | "setDailyTask" | "setDailyActivity" | "setAllowLeave"
            | "setFlashCall" | "setUserID" | "setUserRegisterOK" | "showGame" | "hideGame"
            | "checkScreen" => ExternalValue::Undefined,
            "user_ZingPay" | "user_register" | "showInviteBox" => {
                tracing::info!("ExternalInterface '{name}' called (not applicable in standalone launcher)");
                ExternalValue::Undefined
            }
            _ => {
                tracing::debug!("Unhandled ExternalInterface call: {name}({args:?})");
                ExternalValue::Undefined
            }
        }
    }

    fn on_callback_available(&self, _name: &str) {}

    fn get_id(&self) -> Option<String> {
        Some("Main".to_string())
    }
}

pub struct LauncherFSCommandProvider {
    pub event_loop: EventLoopProxy<LauncherEvent>,
}

impl FsCommandProvider for LauncherFSCommandProvider {
    fn on_fs_command(&self, command: &str, args: &str) -> bool {
        match command {
            "quit" => {
                let _ = self.event_loop.send_event(LauncherEvent::ExitRequested);
                true
            }
            "fullscreen" => {
                match args {
                    "true" => {
                        let _ = self.event_loop.send_event(LauncherEvent::EnterFullScreen);
                    }
                    "false" => {
                        let _ = self.event_loop.send_event(LauncherEvent::ExitFullScreen);
                    }
                    _ => {}
                }
                true
            }
            _ => false,
        }
    }
}
