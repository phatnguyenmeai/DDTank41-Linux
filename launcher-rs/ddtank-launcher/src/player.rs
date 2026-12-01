use crate::audio::ResilientAudioBackend;
use crate::cache::AssetCache;
use crate::config::{LauncherConfig, QualityPreset, TransportMode};
use crate::events::{LauncherEvent, PlayerRunnable};
use crate::external::{LauncherExternalInterfaceProvider, LauncherFSCommandProvider};
use crate::movie_view::MovieView;
use crate::navigator::DdtankNavigatorBackend;
use crate::portal::LaunchSession;
use crate::socket::{SharedSocketStatus, reset_socket_status};
use crate::ui_backend::{LauncherUiBackend, default_vietnamese_font_chains};
use ruffle_core::backend::navigator::OwnedFuture;
use ruffle_core::config::Letterbox;
use ruffle_core::font::DefaultFont;
use ruffle_core::{LoadBehavior, Player, PlayerBuilder, PlayerEvent};
use ruffle_frontend_utils::backends::navigator::FutureSpawner;
use ruffle_frontend_utils::backends::storage::DiskStorageBackend;
use ruffle_frontend_utils::content::{ContentDescriptor, PlayingContent};
use ruffle_render::backend::ViewportDimensions;
use ruffle_render_wgpu::backend::WgpuRenderBackend;
use ruffle_render_wgpu::descriptors::Descriptors;
use ruffle_video_software::backend::SoftwareVideoBackend;
use std::any::Any;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

static NEXT_PLAYER_ID: AtomicI64 = AtomicI64::new(1);

struct WinitExecutor {
    event_loop: EventLoopProxy<LauncherEvent>,
    player_id: i64,
}

impl<E: std::error::Error + 'static> FutureSpawner<E> for WinitExecutor {
    fn spawn(&self, future: OwnedFuture<(), E>) {
        let future = async {
            if let Err(err) = future.await {
                tracing::error!("Ruffle async task error: {err}");
            }
        };

        let event_loop = self.event_loop.clone();
        let scheduler = move |task| {
            let _ = event_loop.send_event(LauncherEvent::TaskPoll(PlayerRunnable(task)));
        };

        let (runnable, task) = async_task::Builder::new()
            .metadata(self.player_id)
            .spawn_local(|_| future, scheduler);
        task.detach();
        runnable.schedule();
    }
}

struct ActivePlayer {
    id: i64,
    player: Arc<Mutex<Player>>,
    session: LaunchSession,
}

pub struct PlayerController {
    active: Option<ActivePlayer>,
    event_loop: EventLoopProxy<LauncherEvent>,
    window: Arc<Window>,
    descriptors: Arc<Descriptors>,
    font_database: Rc<fontdb::Database>,
    tokio_handle: tokio::runtime::Handle,
    socket_status: SharedSocketStatus,
}

impl PlayerController {
    pub fn new(
        event_loop: EventLoopProxy<LauncherEvent>,
        window: Arc<Window>,
        descriptors: Arc<Descriptors>,
        font_database: fontdb::Database,
        tokio_handle: tokio::runtime::Handle,
        socket_status: SharedSocketStatus,
    ) -> Self {
        Self {
            active: None,
            event_loop,
            window,
            descriptors,
            font_database: Rc::new(font_database),
            tokio_handle,
            socket_status,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn session(&self) -> Option<&LaunchSession> {
        self.active.as_ref().map(|a| &a.session)
    }

    #[expect(clippy::too_many_arguments)]
    pub fn start_session(
        &mut self,
        session: LaunchSession,
        transport_mode: TransportMode,
        volume: f32,
        quality: QualityPreset,
        cache_enabled: bool,
        movie_view: MovieView,
        viewport: ViewportDimensions,
    ) -> anyhow::Result<()> {
        self.destroy();

        let player_id = NEXT_PLAYER_ID.fetch_add(1, Ordering::Relaxed);
        let mut builder = PlayerBuilder::new().with_audio(ResilientAudioBackend::new());

        let content_descriptor = ContentDescriptor {
            url: session.swf_url.clone(),
            root_content_path: None,
        };
        let content = Rc::new(PlayingContent::DirectFile(content_descriptor));

        let future_spawner = WinitExecutor {
            event_loop: self.event_loop.clone(),
            player_id,
        };

        let asset_cache = if cache_enabled {
            match AssetCache::new(LauncherConfig::cache_dir(), self.tokio_handle.clone()) {
                Ok(cache) => Some(cache),
                Err(err) => {
                    tracing::warn!("Could not initialize /resource/ disk cache: {err}");
                    None
                }
            }
        } else {
            None
        };

        let navigator = DdtankNavigatorBackend::new(
            session.swf_url.clone(),
            session.portal_base_url.clone(),
            session.session_cookie.clone(),
            future_spawner,
            content,
            transport_mode,
            self.socket_status.clone(),
            self.tokio_handle.clone(),
            asset_cache,
        );

        let renderer = WgpuRenderBackend::new(self.descriptors.clone(), movie_view)
            .map_err(|e| anyhow::anyhow!("Failed to initialize wgpu render backend: {e}"))?;

        let (notification_sender, notification_recv) = async_channel::unbounded();
        let ev_loop = self.event_loop.clone();
        self.tokio_handle.spawn(async move {
            while let Ok(notification) = notification_recv.recv().await {
                if ev_loop
                    .send_event(LauncherEvent::PlayerNotification(notification))
                    .is_err()
                {
                    break;
                }
            }
        });

        let page_url = session
            .portal_base_url
            .join("playgame.aspx")
            .unwrap_or_else(|_| session.portal_base_url.clone());

        builder = builder
            .with_navigator(navigator)
            .with_renderer(renderer)
            .with_video(SoftwareVideoBackend::new())
            .with_storage(Box::new(DiskStorageBackend::new(LauncherConfig::storage_dir())))
            .with_notification_sender(notification_sender)
            .with_external_interface(Box::new(LauncherExternalInterfaceProvider {
                page_url: page_url.clone(),
                event_loop: Some(self.event_loop.clone()),
            }))
            .with_fs_commands(Box::new(LauncherFSCommandProvider {
                event_loop: self.event_loop.clone(),
            }))
            .with_ui(LauncherUiBackend::new(
                self.window.clone(),
                self.event_loop.clone(),
                self.font_database.clone(),
            ))
            .with_autoplay(true)
            .with_letterbox(Letterbox::On)
            .with_max_execution_duration(Duration::MAX)
            .with_quality(quality.to_ruffle())
            .with_load_behavior(LoadBehavior::Streaming)
            .with_spoofed_url(Some(session.swf_url.to_string()))
            .with_page_url(Some(page_url.to_string()))
            .with_viewport_dimensions(viewport.width, viewport.height, viewport.scale_factor);

        let player = builder.build();

        let on_metadata_loop = self.event_loop.clone();
        let on_metadata = move |swf_header: &ruffle_core::swf::HeaderExt| {
            let _ = on_metadata_loop.send_event(LauncherEvent::OnMetadata(swf_header.clone()));
        };

        {
            let mut lock = player.lock().expect("Player lock available");
            crate::crash::set_avm2_callstack(Some(lock.callstack()));
            lock.set_volume(volume.clamp(0.0, 1.0));

            let (sans, serif, mono) = default_vietnamese_font_chains();
            lock.set_default_font(DefaultFont::Sans, sans);
            lock.set_default_font(DefaultFont::Serif, serif);
            lock.set_default_font(DefaultFont::Typewriter, mono);

            lock.fetch_root_movie(
                session.swf_url.to_string(),
                session.flashvars.clone(),
                Box::new(on_metadata),
            );
        }

        self.window
            .set_title(&format!("DDTank 4.1 — {} ({})", session.username, session.portal_base_url));

        self.active = Some(ActivePlayer {
            id: player_id,
            player,
            session,
        });
        Ok(())
    }

    pub fn destroy(&mut self) {
        crate::crash::set_avm2_callstack(None);
        self.active = None;
        reset_socket_status(&self.socket_status);
        self.window.set_title("DDTank 4.1 — Ruffle Launcher");
    }

    pub fn get(&self) -> Option<MutexGuard<'_, Player>> {
        let active = self.active.as_ref()?;
        match active.player.try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::WouldBlock) => {
                // On Windows, Win32 callbacks (WM_SIZE / WM_PAINT / focus) can re-enter
                // the winit event handler while `Player` is mid-tick. Skip gracefully
                // instead of panicking.
                tracing::debug!("Skipping re-entrant Player access while lock is held");
                None
            }
            Err(std::sync::TryLockError::Poisoned(err)) => {
                tracing::error!("Player mutex poisoned; recovering inner guard");
                Some(err.into_inner())
            }
        }
    }

    pub fn handle_event(&self, event: PlayerEvent) -> bool {
        if let Some(mut player) = self.get()
            && player.is_playing()
        {
            return player.handle_event(event);
        }
        false
    }

    pub fn poll(&self, task: PlayerRunnable) {
        if let Some(active) = &self.active
            && *task.0.metadata() == active.id
        {
            task.0.run();
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some(mut player) = self.get() {
            player.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    pub fn set_quality(&self, quality: QualityPreset) {
        if let Some(mut player) = self.get() {
            player.set_quality(quality.to_ruffle());
        }
    }

    /// Automatically rebuilds the CPAL output stream if Windows unplugged/switched audio devices.
    pub fn maybe_recover_audio(&self) {
        if let Some(mut player) = self.get()
            && let Some(audio) = <dyn Any>::downcast_mut::<ResilientAudioBackend>(player.audio_mut())
        {
            audio.maybe_recover();
        }
    }

    /// Manually resets the CPAL output stream onto the current OS default audio device.
    pub fn reset_audio(&self) -> bool {
        if let Some(mut player) = self.get()
            && let Some(audio) = <dyn Any>::downcast_mut::<ResilientAudioBackend>(player.audio_mut())
        {
            return audio.force_rebuild();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_core::tag_utils::SwfMovieData;
    use std::path::PathBuf;
    use url::Url;

    #[test]
    fn ruffle_core_loads_and_ticks_real_loading_swf() {
        let swf_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../Source Flash/FlashSV1/Loading.swf");
        if !swf_path.exists() {
            return;
        }
        let data = std::fs::read(&swf_path).expect("read Loading.swf");
        let movie = SwfMovieData::from_data(
            &data,
            "http://127.0.0.1:16200/flash/Loading.swf?user=test&key=KEY&config=http://127.0.0.1:16200/flash/config.xml".to_string(),
            None,
            None,
        )
        .expect("parse Loading.swf");

        assert_eq!(movie.width().to_pixels() as u32, 1000);
        assert_eq!(movie.height().to_pixels() as u32, 600);

        let page_url = Url::parse("http://127.0.0.1:16200/playgame.aspx").unwrap();
        let player = PlayerBuilder::new()
            .with_movie(movie)
            .with_external_interface(Box::new(LauncherExternalInterfaceProvider {
                page_url,
                event_loop: None,
            }))
            .with_autoplay(true)
            .build();

        let mut lock = player.lock().unwrap();
        let (sans, serif, mono) = default_vietnamese_font_chains();
        lock.set_default_font(DefaultFont::Sans, sans);
        lock.set_default_font(DefaultFont::Serif, serif);
        lock.set_default_font(DefaultFont::Typewriter, mono);
        lock.set_volume(0.75);

        // Tick 5 frames (200ms) headlessly to verify AVM2 startup executes without panicking.
        for _ in 0..5 {
            lock.tick(ruffle_core::FloatDuration::from_millis(40.0));
        }
        assert!(lock.is_playing());
    }
}
