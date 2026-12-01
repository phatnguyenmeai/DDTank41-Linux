use crate::config::{GraphicsBackendPref, LauncherConfig, TransportMode};
use crate::events::LauncherEvent;
use crate::gui::{LauncherUiState, NoticeKind, UiAction};
use crate::input::{winit_input_to_ruffle_key_descriptor, winit_to_ruffle_text_control};
use crate::memory::{MemorySnapshot, sample_memory};
use crate::movie_view::{MovieView, MovieViewRenderer, TOOLBAR_HEIGHT};
use crate::player::PlayerController;
use crate::portal::{LaunchSession, PortalClient};
use crate::socket::{SharedSocketStatus, new_shared_socket_status};
use crate::ui_backend::{LauncherUiBackend, load_egui_vietnamese_fonts};
use anyhow::anyhow;
use egui::ViewportId;
use ruffle_core::events::{ImeEvent, ImeNotification, MouseButton as RuffleMouseButton, MouseWheelDelta, PlayerNotification};
use ruffle_core::{FloatDuration, PlayerEvent};
use ruffle_render::backend::ViewportDimensions;
use ruffle_render_wgpu::backend::{WgpuRenderBackend, create_wgpu_instance};
use ruffle_render_wgpu::descriptors::Descriptors;
use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, Modifiers, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, ImePurpose as WinitImePurpose, Window, WindowAttributes, WindowId};

/// Default DDTank Flash stage dimensions (`1000x600`).
const DEFAULT_STAGE_WIDTH: u32 = 1000;
const DEFAULT_STAGE_HEIGHT: u32 = 600;

/// Cap single-frame delta to avoid huge catch-up spikes after minimize / sleep / Alt-Tab.
const MAX_TICK_DT: Duration = Duration::from_millis(250);

/// How often to refresh the RAM / GPU allocator telemetry shown in the toolbar.
const MEMORY_SAMPLE_INTERVAL: Duration = Duration::from_secs(2);

/// Routine interval to run AVM2 GC + flush Ruffle's unbounded `TexturePool`.
const PERIODIC_RECLAIM_INTERVAL: Duration = Duration::from_secs(45);

/// Minimum cooldown between aggressive GPU-wait reclaims when GPU reserved memory is high.
const HIGH_GPU_RECLAIM_COOLDOWN: Duration = Duration::from_secs(15);

/// Trigger an early GPU-wait reclaim if `wgpu`'s reserved sub-allocator heaps exceed this threshold.
const HIGH_GPU_RESERVED_BYTES: u64 = 384 * 1024 * 1024;

/// Startup options passed from CLI flags.
#[derive(Debug, Clone)]
pub struct StartupOptions {
    pub config: LauncherConfig,
    pub password: String,
    pub auto_login: bool,
    pub direct_swf_url: Option<String>,
    pub start_fullscreen: bool,
    pub show_debug_ui: bool,
    pub graphics: GraphicsBackendPref,
}

struct WindowHost {
    window: Arc<Window>,
    descriptors: Arc<Descriptors>,
    surface: wgpu::Surface<'static>,
    surface_format: wgpu::TextureFormat,
    size: PhysicalSize<u32>,
    egui_winit: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    movie_view_renderer: Arc<MovieViewRenderer>,
    ui_state: LauncherUiState,
    player: PlayerController,
    socket_status: SharedSocketStatus,
    event_loop_proxy: EventLoopProxy<LauncherEvent>,
    tokio_handle: tokio::runtime::Handle,

    minimized: bool,
    occluded: bool,
    mouse_pos: PhysicalPosition<f64>,
    mouse_move_pending: bool,
    modifiers: Modifiers,
    last_tick: Instant,
    next_frame_time: Option<Instant>,
    last_gui_render: Instant,
    repaint_after: Duration,
    last_credentials: Option<(String, String, String)>,
    memory_snapshot: MemorySnapshot,
    last_memory_sample: Instant,
    last_memory_reclaim: Instant,
}

impl WindowHost {
    fn new(
        window: Arc<Window>,
        font_database: fontdb::Database,
        startup: StartupOptions,
        event_loop_proxy: EventLoopProxy<LauncherEvent>,
        tokio_handle: tokio::runtime::Handle,
    ) -> anyhow::Result<Self> {
        let (instance, backend) = select_wgpu_backend(&window, startup.graphics)?;
        let surface = instance.create_surface(window.clone())?;
        let (adapter, device, queue) = futures::executor::block_on(
            request_low_memory_adapter_and_device(
                backend,
                &instance,
                Some(&surface),
                wgpu::PowerPreference::HighPerformance,
            ),
        )
        .map_err(|e| anyhow!("Failed to request GPU adapter/device: {e}"))?;

        // Prevent non-fatal wgpu validation/transient GPU errors from panicking the launcher.
        device.on_uncaptured_error(Arc::new(|err| {
            tracing::error!("wgpu uncaptured GPU error: {err}");
        }));
        device.set_device_lost_callback(|reason, msg| {
            tracing::error!("wgpu device lost ({reason:?}): {msg}");
        });

        let adapter_info = adapter.get_info();
        let render_summary = format!(
            "{:?} on {} ({:?}, driver: {} {})",
            adapter_info.backend,
            adapter_info.name,
            adapter_info.device_type,
            adapter_info.driver,
            adapter_info.driver_info
        );
        tracing::info!("Using graphics backend {render_summary}");
        crate::crash::set_render_info(render_summary);

        let supported_formats = surface.get_capabilities(&adapter).formats;
        let preferred_formats = [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Bgra8Unorm,
        ];
        let surface_format = preferred_formats
            .iter()
            .find(|f| supported_formats.contains(f))
            .copied()
            .or_else(|| supported_formats.first().copied())
            .ok_or_else(|| anyhow!("No supported wgpu surface formats"))?;

        let size = window.inner_size();
        surface.configure(
            &device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: surface_format,
                color_space: wgpu::SurfaceColorSpace::Auto,
                width: size.width.max(1),
                height: size.height.max(1),
                present_mode: Default::default(),
                desired_maximum_frame_latency: 2,
                alpha_mode: Default::default(),
                view_formats: Default::default(),
            },
        );

        let descriptors = Arc::new(Descriptors::new(instance, adapter, device, queue));

        let egui_ctx = egui::Context::default();
        egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        egui_ctx.set_visuals(egui::Visuals::dark());
        egui_ctx.set_fonts(load_egui_vietnamese_fonts(&font_database));

        let mut egui_winit = egui_winit::State::new(
            egui_ctx,
            ViewportId::ROOT,
            window.as_ref(),
            None,
            None,
            None,
        );
        egui_winit.set_max_texture_side(descriptors.limits.max_texture_dimension_2d as usize);

        let movie_view_renderer = Arc::new(MovieViewRenderer::new(
            &descriptors.device,
            surface_format,
            window.fullscreen().is_none(),
            size.height.max(1),
            window.scale_factor(),
        ));

        let egui_renderer = egui_wgpu::Renderer::new(
            &descriptors.device,
            surface_format,
            egui_wgpu::RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: false,
                predictable_texture_filtering: false,
            },
        );

        let socket_status = new_shared_socket_status();
        let player = PlayerController::new(
            event_loop_proxy.clone(),
            window.clone(),
            descriptors.clone(),
            font_database,
            tokio_handle.clone(),
            socket_status.clone(),
        );

        let ui_state = LauncherUiState::new(
            startup.config,
            startup.password,
            startup.show_debug_ui,
        );

        if startup.start_fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let now = Instant::now();
        let initial_memory = sample_memory(&descriptors.device);

        let mut host = Self {
            window,
            descriptors,
            surface,
            surface_format,
            size,
            egui_winit,
            egui_renderer,
            movie_view_renderer,
            ui_state,
            player,
            socket_status,
            event_loop_proxy,
            tokio_handle,
            minimized: false,
            occluded: false,
            mouse_pos: PhysicalPosition::new(0.0, 0.0),
            mouse_move_pending: false,
            modifiers: Modifiers::default(),
            last_tick: now,
            next_frame_time: None,
            last_gui_render: now,
            repaint_after: Duration::ZERO,
            last_credentials: None,
            memory_snapshot: initial_memory,
            last_memory_sample: now,
            last_memory_reclaim: now,
        };

        if let Some(swf_url) = startup.direct_swf_url {
            host.launch_direct_swf(&swf_url, host.ui_state.config.transport);
        } else if startup.auto_login
            && !host.ui_state.config.last_username.is_empty()
            && !host.ui_state.password.is_empty()
        {
            let server_url = host.ui_state.config.server_url.clone();
            let username = host.ui_state.config.last_username.clone();
            let password = host.ui_state.password.clone();
            host.trigger_login(server_url, username, password);
        }

        Ok(host)
    }

    fn has_toolbar(&self) -> bool {
        self.player.is_active() && self.window.fullscreen().is_none()
    }

    fn toolbar_height_px_for(&self, active: bool) -> f64 {
        if active && self.window.fullscreen().is_none() {
            TOOLBAR_HEIGHT as f64 * self.window.scale_factor()
        } else {
            0.0
        }
    }

    fn toolbar_height_px(&self) -> f64 {
        self.toolbar_height_px_for(self.player.is_active())
    }

    fn movie_viewport_for(&self, active: bool) -> ViewportDimensions {
        let max_dim = self.descriptors.limits.max_texture_dimension_2d.max(1);
        let scale_factor = self.window.scale_factor();
        let offset = self.toolbar_height_px_for(active) as u32;
        ViewportDimensions {
            width: self.size.width.clamp(1, max_dim),
            height: self.size.height.saturating_sub(offset).clamp(1, max_dim),
            scale_factor,
        }
    }

    fn movie_viewport(&self) -> ViewportDimensions {
        self.movie_viewport_for(self.player.is_active())
    }

    fn window_to_movie_position(&self, pos: PhysicalPosition<f64>) -> (f64, f64) {
        (pos.x, pos.y - self.toolbar_height_px())
    }

    fn movie_to_window_position(&self, x: f64, y: f64) -> PhysicalPosition<f64> {
        PhysicalPosition::new(x, y + self.toolbar_height_px())
    }

    fn reconfigure_surface(&self) {
        if self.size.width == 0 || self.size.height == 0 {
            return;
        }
        let max_dim = self.descriptors.limits.max_texture_dimension_2d.max(1);
        self.surface.configure(
            &self.descriptors.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: self.surface_format,
                color_space: wgpu::SurfaceColorSpace::Auto,
                width: self.size.width.clamp(1, max_dim),
                height: self.size.height.clamp(1, max_dim),
                present_mode: Default::default(),
                desired_maximum_frame_latency: 2,
                alpha_mode: Default::default(),
                view_formats: Default::default(),
            },
        );
        self.movie_view_renderer.update_resolution(
            &self.descriptors,
            self.has_toolbar(),
            self.size.height,
            self.window.scale_factor(),
        );
        // Reclaim replaced swapchain/render target allocations promptly during resize drags.
        let _ = self.descriptors.device.poll(wgpu::PollType::Poll);
    }

    fn sync_player_viewport(&self) {
        let dims = self.movie_viewport();
        if let Some(mut player) = self.player.get() {
            player.set_viewport_dimensions(dims);
        }
        self.movie_view_renderer.update_resolution(
            &self.descriptors,
            self.has_toolbar(),
            self.size.height.max(1),
            self.window.scale_factor(),
        );
    }

    fn launch_session(&mut self, session: LaunchSession) {
        // Compute viewport assuming toolbar will be active so MovieView starts at exact 1000x600.
        let viewport = self.movie_viewport_for(true);
        let movie_view = MovieView::new(
            self.movie_view_renderer.clone(),
            &self.descriptors.device,
            viewport.width,
            viewport.height,
        );
        match self.player.start_session(
            session,
            self.ui_state.config.transport,
            self.ui_state.config.effective_volume(),
            self.ui_state.config.quality,
            self.ui_state.config.cache_enabled,
            movie_view,
            viewport,
        ) {
            Ok(()) => {
                let now = Instant::now();
                self.ui_state.busy = false;
                self.ui_state.notice = None;
                self.last_tick = now;
                self.last_memory_sample = now;
                self.last_memory_reclaim = now;
                self.sync_player_viewport();
                self.window.request_redraw();
            }
            Err(err) => {
                self.ui_state.busy = false;
                self.ui_state.set_notice(NoticeKind::Error, format!("{err}"));
            }
        }
    }

    fn launch_direct_swf(&mut self, swf_url: &str, transport: TransportMode) {
        self.ui_state.config.transport = transport;
        self.last_credentials = None;
        match PortalClient::direct_swf_session(swf_url) {
            Ok(session) => self.launch_session(session),
            Err(err) => self.ui_state.set_notice(NoticeKind::Error, err.to_string()),
        }
    }

    fn trigger_login(&mut self, server_url: String, username: String, password: String) {
        self.last_credentials = Some((server_url.clone(), username.clone(), password.clone()));
        self.ui_state.busy = true;
        self.ui_state
            .set_notice(NoticeKind::Info, format!("Đang đăng nhập vào {server_url}..."));
        let proxy = self.event_loop_proxy.clone();
        self.tokio_handle.spawn(async move {
            let result = async {
                let portal = PortalClient::new(&server_url)?;
                portal.login(&username, &password).await
            }
            .await;
            match result {
                Ok(session) => {
                    let _ = proxy.send_event(LauncherEvent::LoginSucceeded(session));
                }
                Err(err) => {
                    let _ = proxy.send_event(LauncherEvent::LoginFailed(err.to_string()));
                }
            }
        });
    }

    fn trigger_register(&mut self, server_url: String, username: String, password: String) {
        self.ui_state.busy = true;
        self.ui_state.set_notice(
            NoticeKind::Info,
            format!("Đang đăng ký tài khoản '{username}'..."),
        );
        let proxy = self.event_loop_proxy.clone();
        self.tokio_handle.spawn(async move {
            let result = async {
                let portal = PortalClient::new(&server_url)?;
                portal.register(&username, &password).await
            }
            .await;
            match result {
                Ok(created) => {
                    let _ = proxy.send_event(LauncherEvent::RegisterSucceeded { created, username });
                }
                Err(err) => {
                    let _ = proxy.send_event(LauncherEvent::RegisterFailed(err.to_string()));
                }
            }
        });
    }

    fn toggle_fullscreen(&mut self) {
        let next = if self.window.fullscreen().is_some() {
            None
        } else {
            Some(Fullscreen::Borderless(None))
        };
        self.window.set_fullscreen(next);
        self.sync_player_viewport();
        self.window.request_redraw();
    }

    fn process_ui_actions(&mut self, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::Login {
                    server_url,
                    username,
                    password,
                    transport,
                } => {
                    self.ui_state.config.transport = transport;
                    self.trigger_login(server_url, username, password);
                }
                UiAction::Register {
                    server_url,
                    username,
                    password,
                } => {
                    self.trigger_register(server_url, username, password);
                }
                UiAction::LaunchDirectSwf { swf_url, transport } => {
                    self.launch_direct_swf(&swf_url, transport);
                }
                UiAction::VolumeChanged(vol) => {
                    self.player.set_volume(vol);
                }
                UiAction::QualityChanged(quality) => {
                    self.player.set_quality(quality);
                }
                UiAction::ResetAudio => {
                    let ok = self.player.reset_audio();
                    tracing::info!("Manual audio device reset: ok={ok}");
                }
                UiAction::ReclaimMemory => {
                    self.run_memory_reclaim(true, "manual");
                    self.window.request_redraw();
                }
                UiAction::ClearCache => {
                    match crate::cache::clear_cache_dir(&LauncherConfig::cache_dir()) {
                        Ok(()) => {
                            self.ui_state.refresh_cache_stats();
                            self.ui_state.set_notice(
                                NoticeKind::Success,
                                "Đã xóa cache tài nguyên /resource/.",
                            );
                        }
                        Err(err) => {
                            self.ui_state.set_notice(
                                NoticeKind::Error,
                                format!("Không thể xóa cache: {err}"),
                            );
                        }
                    }
                }
                UiAction::ToggleFullscreen => {
                    self.toggle_fullscreen();
                }
                UiAction::ReloadGame => {
                    if let Some((server_url, username, password)) = self.last_credentials.clone() {
                        // Mint a fresh one-time key from Tank.Web instead of reusing a consumed key.
                        self.player.destroy();
                        self.next_frame_time = None;
                        self.trigger_login(server_url, username, password);
                    } else if let Some(sess) = self.player.session().cloned() {
                        self.launch_session(sess);
                    }
                }
                UiAction::Logout => {
                    self.player.destroy();
                    self.next_frame_time = None;
                    if self.window.fullscreen().is_some() {
                        self.window.set_fullscreen(None);
                    }
                    self.ui_state.refresh_cache_stats();
                    self.sync_player_viewport();
                    self.window.request_redraw();
                }
            }
        }
    }

    fn handle_user_event(&mut self, event_loop: &ActiveEventLoop, event: LauncherEvent) {
        match event {
            LauncherEvent::TaskPoll(runnable) => {
                self.player.poll(runnable);
                self.request_redraw_if_needed();
            }
            LauncherEvent::PlayerNotification(notification) => match notification {
                PlayerNotification::ImeNotification(ime) => match ime {
                    ImeNotification::ImeReady { purpose, cursor_area } => {
                        self.window.set_ime_allowed(true);
                        self.window.set_ime_purpose(match purpose {
                            ruffle_core::events::ImePurpose::Standard => WinitImePurpose::Normal,
                            ruffle_core::events::ImePurpose::Password => WinitImePurpose::Password,
                        });
                        self.window.set_ime_cursor_area(
                            self.movie_to_window_position(cursor_area.x.max(0.0), cursor_area.y.max(0.0)),
                            PhysicalSize::new(cursor_area.width.max(0.0), cursor_area.height.max(0.0)),
                        );
                    }
                    ImeNotification::ImePurposeUpdated(purpose) => {
                        self.window.set_ime_purpose(match purpose {
                            ruffle_core::events::ImePurpose::Standard => WinitImePurpose::Normal,
                            ruffle_core::events::ImePurpose::Password => WinitImePurpose::Password,
                        });
                    }
                    ImeNotification::ImeCursorAreaUpdated(area) => {
                        self.window.set_ime_cursor_area(
                            self.movie_to_window_position(area.x.max(0.0), area.y.max(0.0)),
                            PhysicalSize::new(area.width.max(0.0), area.height.max(0.0)),
                        );
                    }
                    ImeNotification::ImeNotReady => {
                        self.window.set_ime_allowed(false);
                    }
                },
            },
            LauncherEvent::OnMetadata(header) => {
                tracing::info!(
                    "Loaded root SWF: {}x{} @ {:.1} fps",
                    header.stage_size().width().to_pixels(),
                    header.stage_size().height().to_pixels(),
                    header.frame_rate().to_f32()
                );
                self.sync_player_viewport();
                self.window.request_redraw();
            }
            LauncherEvent::LoginSucceeded(session) => {
                self.launch_session(session);
            }
            LauncherEvent::LoginFailed(msg) => {
                self.ui_state.busy = false;
                self.ui_state.set_notice(NoticeKind::Error, msg);
                self.window.request_redraw();
            }
            LauncherEvent::RegisterSucceeded { created, username } => {
                self.ui_state.busy = false;
                if created {
                    self.ui_state.set_notice(
                        NoticeKind::Success,
                        format!("Đã tạo tài khoản '{username}'. Nhấn 'Đăng nhập & Chơi' để vào game!"),
                    );
                } else {
                    self.ui_state.set_notice(
                        NoticeKind::Info,
                        format!("Tài khoản '{username}' đã tồn tại. Bạn có thể đăng nhập ngay."),
                    );
                }
                self.window.request_redraw();
            }
            LauncherEvent::RegisterFailed(msg) => {
                self.ui_state.busy = false;
                self.ui_state.set_notice(NoticeKind::Error, msg);
                self.window.request_redraw();
            }
            LauncherEvent::EnterFullScreen => {
                self.window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                self.sync_player_viewport();
                self.window.request_redraw();
            }
            LauncherEvent::ExitFullScreen => {
                if self.window.fullscreen().is_some() {
                    self.window.set_fullscreen(None);
                    self.sync_player_viewport();
                    self.window.request_redraw();
                }
            }
            LauncherEvent::ExitRequested => {
                event_loop.exit();
            }
            LauncherEvent::SwfLoadFailed(msg) => {
                self.player.destroy();
                self.next_frame_time = None;
                self.ui_state.set_notice(NoticeKind::Error, msg);
                self.window.request_redraw();
            }
            LauncherEvent::GameDisconnected(reason) => {
                self.player.destroy();
                self.next_frame_time = None;
                if self.window.fullscreen().is_some() {
                    self.window.set_fullscreen(None);
                }
                self.ui_state.busy = false;
                self.ui_state.set_notice(NoticeKind::Error, reason);
                self.sync_player_viewport();
                self.window.request_redraw();
            }
        }
    }

    fn handle_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            if !self.minimized && !self.occluded && self.size.width > 0 && self.size.height > 0 {
                self.render();
            }
            return;
        }

        if let WindowEvent::Resized(size) = &event {
            self.minimized = size.width == 0 || size.height == 0;
            if !self.minimized && *size != self.size {
                self.size = *size;
                self.reconfigure_surface();
                self.sync_player_viewport();
            }
        }

        if let WindowEvent::ScaleFactorChanged { .. } = &event {
            if !self.minimized {
                self.reconfigure_surface();
                self.sync_player_viewport();
                self.window.request_redraw();
            }
        }

        // Global F11 fullscreen shortcut when playing.
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    state: ElementState::Pressed,
                    logical_key: Key::Named(NamedKey::F11),
                    ..
                },
            ..
        } = &event
        {
            if self.player.is_active() {
                self.toggle_fullscreen();
                return;
            }
        }

        // Prevent egui from stealing Tab while playing inside Flash.
        let skip_egui = self.player.is_active()
            && matches!(
                &event,
                WindowEvent::KeyboardInput {
                    event: KeyEvent {
                        logical_key: Key::Named(NamedKey::Tab),
                        ..
                    },
                    ..
                }
            );

        if !skip_egui {
            let resp = self.egui_winit.on_window_event(&self.window, &event);
            if resp.repaint {
                self.window.request_redraw();
            }
            if resp.consumed {
                return;
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(_) => {
                self.window.request_redraw();
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                if !occluded {
                    self.window.request_redraw();
                }
            }
            WindowEvent::Focused(true) => {
                self.handle_player_event(PlayerEvent::FocusGained);
            }
            WindowEvent::Focused(false) => {
                self.handle_player_event(PlayerEvent::FocusLost);
            }
            WindowEvent::CursorMoved { position, .. } => {
                if position != self.mouse_pos {
                    self.mouse_pos = position;
                    self.mouse_move_pending = true;
                }
            }
            WindowEvent::CursorEntered { .. } => {
                if let Some(mut player) = self.player.get() {
                    player.set_mouse_in_stage(true);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.flush_mouse_move();
                if let Some(mut player) = self.player.get() {
                    player.set_mouse_in_stage(false);
                }
                self.handle_player_event(PlayerEvent::MouseLeave);
            }
            WindowEvent::MouseInput { button, state, .. } => {
                if !self.player.is_active() {
                    return;
                }
                let (x, y) = self.window_to_movie_position(self.mouse_pos);
                if y < 0.0 {
                    return;
                }
                let button = match button {
                    MouseButton::Left => RuffleMouseButton::Left,
                    MouseButton::Right => RuffleMouseButton::Right,
                    MouseButton::Middle => RuffleMouseButton::Middle,
                    _ => RuffleMouseButton::Unknown,
                };
                let ev = match state {
                    ElementState::Pressed => PlayerEvent::MouseDown {
                        x,
                        y,
                        button,
                        index: None,
                    },
                    ElementState::Released => PlayerEvent::MouseUp { x, y, button },
                };
                self.handle_player_event(ev);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.player.is_active() {
                    return;
                }
                let delta = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => MouseWheelDelta::Lines(dy.into()),
                    MouseScrollDelta::PixelDelta(pos) => MouseWheelDelta::Pixels(pos.y),
                };
                self.handle_player_event(PlayerEvent::MouseWheel { delta });
            }
            WindowEvent::ModifiersChanged(new_mods) => {
                self.modifiers = new_mods;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if !self.player.is_active() {
                    return;
                }
                if let KeyEvent {
                    state: ElementState::Pressed,
                    logical_key: Key::Named(NamedKey::Escape),
                    ..
                } = &event
                {
                    if self.window.fullscreen().is_some() {
                        let _ = self.event_loop_proxy.send_event(LauncherEvent::ExitFullScreen);
                    }
                }

                let key = winit_input_to_ruffle_key_descriptor(&event);
                match event.state {
                    ElementState::Pressed => {
                        self.handle_player_event(PlayerEvent::KeyDown { key });
                        if let Some(control_code) =
                            winit_to_ruffle_text_control(&event, self.modifiers)
                        {
                            self.handle_player_event(PlayerEvent::TextControl {
                                code: control_code,
                            });
                        } else if let Some(text) = event.text {
                            for codepoint in text.chars() {
                                self.handle_player_event(PlayerEvent::TextInput { codepoint });
                            }
                        }
                    }
                    ElementState::Released => {
                        self.handle_player_event(PlayerEvent::KeyUp { key });
                    }
                }
            }
            WindowEvent::Ime(ime) => {
                if !self.player.is_active() {
                    return;
                }
                match ime {
                    Ime::Enabled | Ime::Disabled => {}
                    Ime::Preedit(text, cursor) => {
                        self.handle_player_event(PlayerEvent::Ime(ImeEvent::Preedit(text, cursor)));
                    }
                    Ime::Commit(text) => {
                        self.handle_player_event(PlayerEvent::Ime(ImeEvent::Commit(text)));
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_player_event(&mut self, event: PlayerEvent) -> bool {
        self.flush_mouse_move();
        let handled = self.player.handle_event(event);
        self.request_redraw_if_needed();
        handled
    }

    fn flush_mouse_move(&mut self) {
        if !std::mem::take(&mut self.mouse_move_pending) {
            return;
        }
        if self.player.is_active() {
            let (x, y) = self.window_to_movie_position(self.mouse_pos);
            self.player.handle_event(PlayerEvent::MouseMove { x, y });
            self.request_redraw_if_needed();
        }
    }

    /// Requests a window redraw when Ruffle or egui has new output to display.
    ///
    /// Actual `Player::render()` GPU work is deferred until `WindowHost::render()` so
    /// bursty input / `TaskPoll` events never submit multiple back-to-back Flash GPU
    /// frames before `RedrawRequested` presents and polls `device.poll(...)`.
    fn request_redraw_if_needed(&self) {
        if self.minimized || self.occluded {
            return;
        }
        let player_needs = self.player.get().as_ref().is_some_and(|p| p.needs_render());
        let gui_needs = Instant::now().duration_since(self.last_gui_render) >= self.repaint_after;
        if player_needs || gui_needs {
            self.window.request_redraw();
        }
    }

    fn run_memory_reclaim(&mut self, wait_for_gpu: bool, reason: &str) {
        let before = sample_memory(&self.descriptors.device);
        let gc_stats = self.player.reclaim_memory(wait_for_gpu);
        let after = sample_memory(&self.descriptors.device);
        self.memory_snapshot = after;
        let now = Instant::now();
        self.last_memory_sample = now;
        self.last_memory_reclaim = now;
        if let Some((gc_before, gc_after)) = gc_stats {
            tracing::info!(
                "Memory reclaim ({reason}, wait_gpu={wait_for_gpu}): RAM {:.0}->{:.0} MB, \
                 GPU alloc/res {:.0}/{:.0} -> {:.0}/{:.0} MB, GC objects {gc_before}->{gc_after}",
                before.display_ram_mb(),
                after.display_ram_mb(),
                before.gpu_allocated_mb(),
                before.gpu_reserved_mb(),
                after.gpu_allocated_mb(),
                after.gpu_reserved_mb(),
            );
        }
    }

    fn maybe_maintain_memory(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_memory_sample) < MEMORY_SAMPLE_INTERVAL {
            return;
        }
        self.last_memory_sample = now;
        self.memory_snapshot = sample_memory(&self.descriptors.device);

        if !self.player.is_active() {
            return;
        }

        let since_reclaim = now.duration_since(self.last_memory_reclaim);
        if since_reclaim >= PERIODIC_RECLAIM_INTERVAL {
            self.run_memory_reclaim(false, "periodic");
        } else if self.memory_snapshot.gpu_reserved_bytes >= HIGH_GPU_RESERVED_BYTES
            && since_reclaim >= HIGH_GPU_RECLAIM_COOLDOWN
        {
            self.run_memory_reclaim(true, "high_gpu_pressure");
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.flush_mouse_move();

        if self.player.is_active() {
            self.player.maybe_recover_audio();
            let now = Instant::now();
            let raw_dt = now.duration_since(self.last_tick);
            if !raw_dt.is_zero() {
                self.last_tick = now;
                let clamped_dt = FloatDuration::from_std(raw_dt.min(MAX_TICK_DT));
                self.next_frame_time = self.player.get().map(|mut p| {
                    p.tick(clamped_dt);
                    now + p.time_til_next_frame().max(Duration::from_millis(1))
                });
            }
            self.maybe_maintain_memory();
        }

        self.request_redraw_if_needed();

        if let Some(next_frame) = self.next_frame_time {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_frame));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }

    fn render(&mut self) {
        if self.size.width == 0 || self.size.height == 0 {
            return;
        }

        let surface_texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.reconfigure_surface();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Validation => {
                tracing::error!("wgpu surface validation error; reconfiguring surface");
                self.reconfigure_surface();
                return;
            }
        };

        self.last_gui_render = Instant::now();
        let is_playing = self.player.is_active();
        let is_fullscreen = self.window.fullscreen().is_some();
        let session_clone = self.player.session().cloned();
        let raw_input = self.egui_winit.take_egui_input(&self.window);
        let memory_snapshot = self.memory_snapshot;

        // Render Flash into `MovieView` at most once per presented frame, paired directly
        // with `device.poll(...)` below so staging belts and transient buffers cannot queue up.
        if let Some(mut player_guard) = self.player.get()
            && player_guard.needs_render()
        {
            player_guard.render();
        }

        let mut actions = Vec::new();
        let mut full_output = {
            let mut player_guard = self.player.get();
            self.egui_winit.egui_ctx().run_ui(raw_input, |ui| {
                actions = self.ui_state.show(
                    ui,
                    is_playing,
                    is_fullscreen,
                    session_clone.as_ref(),
                    &self.socket_status,
                    &memory_snapshot,
                    player_guard.as_deref_mut(),
                );
            })
        };

        self.repaint_after = full_output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|o| o.repaint_delay)
            .unwrap_or(Duration::from_secs(1));

        if !self.egui_winit.egui_ctx().egui_wants_pointer_input()
            && let Some(player_guard) = self.player.get()
            && let Some(ui_backend) = <dyn Any>::downcast_ref::<LauncherUiBackend>(player_guard.ui())
        {
            full_output.platform_output.cursor_icon = ui_backend.cursor();
        }
        self.egui_winit
            .handle_platform_output(&self.window, full_output.platform_output);

        let clipped_primitives = self
            .egui_winit
            .egui_ctx()
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.size.width.max(1), self.size.height.max(1)],
            pixels_per_point: self.window.scale_factor() as f32,
        };

        let mut encoder =
            self.descriptors
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("ddtank_launcher_encoder"),
                });

        for (id, image_deltas) in full_output.textures_delta.set.drain() {
            for image_delta in &image_deltas {
                self.egui_renderer.update_texture(
                    &self.descriptors.device,
                    &self.descriptors.queue,
                    id,
                    image_delta,
                );
            }
        }

        let mut command_buffers = self.egui_renderer.update_buffers(
            &self.descriptors.device,
            &self.descriptors.queue,
            &mut encoder,
            &clipped_primitives,
            &screen_descriptor,
        );

        {
            let mut player_guard = self.player.get();
            let movie_view = player_guard.as_deref_mut().and_then(|p| {
                <dyn Any>::downcast_ref::<WgpuRenderBackend<MovieView>>(p.renderer_mut())
                    .map(|r| r.target())
            });

            let surface_view = surface_texture.texture.create_view(&Default::default());
            let mut render_pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ddtank_main_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &surface_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime();

            if let Some(mv) = movie_view {
                mv.render(&self.movie_view_renderer, &mut render_pass);
            }
            self.egui_renderer
                .render(&mut render_pass, &clipped_primitives, &screen_descriptor);
        }

        command_buffers.push(encoder.finish());
        self.descriptors.queue.submit(command_buffers);

        for id in full_output.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }

        self.window.pre_present_notify();
        self.descriptors.queue.present(surface_texture);

        // Promptly reclaim completed GPU staging buffers & destroyed textures.
        let _ = self.descriptors.device.poll(wgpu::PollType::Poll);

        if !actions.is_empty() {
            self.process_ui_actions(actions);
        }
    }
}

pub struct LauncherApp {
    host: Option<WindowHost>,
    runtime: Option<tokio::runtime::Runtime>,
    event_loop_proxy: EventLoopProxy<LauncherEvent>,
    startup: Option<StartupOptions>,
    font_database: Option<fontdb::Database>,
}

impl LauncherApp {
    pub fn run(startup: StartupOptions) -> anyhow::Result<()> {
        let event_loop = EventLoop::<LauncherEvent>::with_user_event().build()?;
        let event_loop_proxy = event_loop.create_proxy();

        let mut font_database = fontdb::Database::default();
        font_database.load_system_fonts();
        tracing::info!("Indexed {} system font faces", font_database.len());

        let runtime = tokio::runtime::Runtime::new()?;

        let mut app = Self {
            host: None,
            runtime: Some(runtime),
            event_loop_proxy,
            startup: Some(startup),
            font_database: Some(font_database),
        };

        event_loop.run_app(&mut app)?;
        Ok(())
    }
}

impl ApplicationHandler<LauncherEvent> for LauncherApp {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        let Some(runtime) = self.runtime.as_ref() else {
            return;
        };
        let _guard = runtime.enter();
        if cause == StartCause::Init && self.host.is_none() {
            let initial_size = LogicalSize::new(
                DEFAULT_STAGE_WIDTH,
                DEFAULT_STAGE_HEIGHT + TOOLBAR_HEIGHT,
            );
            let attrs = WindowAttributes::default()
                .with_title("DDTank 4.1 — Ruffle Launcher")
                .with_inner_size(initial_size)
                .with_min_inner_size(LogicalSize::new(640, 420));

            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("Failed to create launcher window"),
            );

            let startup = self.startup.take().expect("startup options present");
            let font_database = self.font_database.take().unwrap_or_default();
            let host = WindowHost::new(
                window,
                font_database,
                startup,
                self.event_loop_proxy.clone(),
                runtime.handle().clone(),
            )
            .expect("Failed to initialize GPU / GUI host");

            self.host = Some(host);
        }
    }

    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: LauncherEvent) {
        let _guard = self.runtime.as_ref().map(|r| r.enter());
        if let Some(host) = &mut self.host {
            host.handle_user_event(event_loop, event);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let _guard = self.runtime.as_ref().map(|r| r.enter());
        if let Some(host) = &mut self.host {
            host.handle_window_event(event_loop, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let _guard = self.runtime.as_ref().map(|r| r.enter());
        if let Some(host) = &mut self.host {
            host.about_to_wait(event_loop);
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        {
            let _guard = self.runtime.as_ref().map(|r| r.enter());
            let _ = self.host.take();
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
    }
}

fn select_wgpu_backend(
    window: &Arc<Window>,
    pref: GraphicsBackendPref,
) -> anyhow::Result<(wgpu::Instance, wgpu::Backends)> {
    // On Windows, prefer DX12 over Vulkan by default: Windows Vulkan layers
    // (Optimus/OBS/screen-recorder hooks) frequently cause mid-session TDR/device-lost
    // crashes, whereas DX12 is the native Windows driver path.
    let order: &[wgpu::Backends] = match pref {
        GraphicsBackendPref::Dx12 => &[wgpu::Backends::DX12, wgpu::Backends::VULKAN, wgpu::Backends::GL],
        GraphicsBackendPref::Vulkan => &[wgpu::Backends::VULKAN, wgpu::Backends::DX12, wgpu::Backends::GL],
        GraphicsBackendPref::Gl => &[wgpu::Backends::GL, wgpu::Backends::DX12, wgpu::Backends::VULKAN],
        GraphicsBackendPref::Auto => {
            #[cfg(target_os = "windows")]
            {
                &[wgpu::Backends::DX12, wgpu::Backends::VULKAN, wgpu::Backends::GL]
            }
            #[cfg(target_os = "macos")]
            {
                &[wgpu::Backends::METAL, wgpu::Backends::VULKAN, wgpu::Backends::GL]
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            {
                &[wgpu::Backends::VULKAN, wgpu::Backends::GL]
            }
        }
    };

    for &backend in order {
        let instance = create_wgpu_instance(
            backend,
            wgpu::BackendOptions::default(),
            Some(Box::new(window.clone())),
        );
        if !futures::executor::block_on(instance.enumerate_adapters(backend)).is_empty() {
            return Ok((instance, backend));
        }
    }
    Err(anyhow!("No compatible wgpu graphics backend found"))
}

/// Requests a `wgpu` adapter + device matching Ruffle's required limits/features,
/// but configured with [`wgpu::MemoryHints::MemoryUsage`] instead of Ruffle's default
/// `MemoryHints::Performance`.
///
/// In `wgpu-hal` 30.x (DX12 / Vulkan `gpu-allocator`), `Performance` allocates 128–256 MiB
/// device memory blocks and 64–128 MiB host blocks per heap type, causing massive VRAM/shared-RAM
/// bloat when textures fragment over long play sessions. `MemoryUsage` reduces block sizes to
/// 8–64 MiB (device) and 4–32 MiB (host).
async fn request_low_memory_adapter_and_device(
    backend: wgpu::Backends,
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
    power_preference: wgpu::PowerPreference,
) -> anyhow::Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .map_err(|e| anyhow!("No compatible GPU adapter for {backend:?}: {e}"))?;

    let mut limits = wgpu::Limits::downlevel_webgl2_defaults();
    limits = limits.using_resolution(adapter.limits());
    limits = limits.using_alignment(adapter.limits());
    limits.max_uniform_buffer_binding_size = adapter.limits().max_uniform_buffer_binding_size;
    limits.max_inter_stage_shader_variables = adapter.limits().max_inter_stage_shader_variables;
    limits.max_color_attachments = 4;

    let optional_features = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
        | wgpu::Features::TEXTURE_COMPRESSION_BC
        | wgpu::Features::FLOAT32_FILTERABLE;
    let features = optional_features & adapter.features();

    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("ddtank_launcher_low_memory_device"),
            required_features: features,
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        })
        .await
        .map_err(|e| anyhow!("Failed to create wgpu device: {e}"))?;

    Ok((adapter, device, queue))
}
