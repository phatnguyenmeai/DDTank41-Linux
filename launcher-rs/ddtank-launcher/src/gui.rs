use crate::cache::{CacheDiskStats, scan_cache_dir};
use crate::config::{LauncherConfig, QualityPreset, TransportMode};
use crate::memory::MemorySnapshot;
use crate::movie_view::TOOLBAR_HEIGHT;
use crate::portal::LaunchSession;
use crate::socket::{SharedSocketStatus, SocketStatus, snapshot_socket_status};
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2};
use ruffle_core::Player;

#[derive(Debug, Clone)]
pub enum UiAction {
    Login {
        server_url: String,
        username: String,
        password: String,
        transport: TransportMode,
    },
    Register {
        server_url: String,
        username: String,
        password: String,
    },
    LaunchDirectSwf {
        swf_url: String,
        transport: TransportMode,
    },
    VolumeChanged(f32),
    QualityChanged(QualityPreset),
    ResetAudio,
    ReclaimMemory,
    ClearCache,
    ToggleFullscreen,
    ReloadGame,
    Logout,
}

#[derive(Debug, Clone)]
pub enum NoticeKind {
    Info,
    Success,
    Error,
}

pub struct LauncherUiState {
    pub config: LauncherConfig,
    pub password: String,
    pub direct_swf_url: String,
    pub busy: bool,
    pub notice: Option<(NoticeKind, String)>,
    pub show_debug_ui: bool,
    pub cache_stats: CacheDiskStats,
}

impl LauncherUiState {
    pub fn new(config: LauncherConfig, initial_password: String, show_debug_ui: bool) -> Self {
        let cache_stats = scan_cache_dir(&LauncherConfig::cache_dir());
        Self {
            config,
            password: initial_password,
            direct_swf_url: String::new(),
            busy: false,
            notice: None,
            show_debug_ui,
            cache_stats,
        }
    }

    pub fn refresh_cache_stats(&mut self) {
        self.cache_stats = scan_cache_dir(&LauncherConfig::cache_dir());
    }

    pub fn set_notice(&mut self, kind: NoticeKind, msg: impl Into<String>) {
        self.notice = Some((kind, msg.into()));
    }

    /// Renders either the full-window Login/Register screen (when no game is active)
    /// or the slim 32px in-game toolbar (when playing in windowed mode).
    #[expect(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        is_playing: bool,
        is_fullscreen: bool,
        session: Option<&LaunchSession>,
        socket_status: &SharedSocketStatus,
        memory: &MemorySnapshot,
        player: Option<&mut Player>,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();

        if is_playing {
            if !is_fullscreen {
                self.show_game_toolbar(ui, session, socket_status, memory, &mut actions);
            }
            if let Some(player) = player
                && self.show_debug_ui
            {
                let offset = if is_fullscreen {
                    0.0
                } else {
                    TOOLBAR_HEIGHT as f64 * ui.ctx().pixels_per_point() as f64
                };
                player.show_debug_ui(ui.ctx(), offset);
            }
        } else {
            self.show_login_screen(ui, &mut actions);
        }

        actions
    }

    fn show_game_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        session: Option<&LaunchSession>,
        socket_status: &SharedSocketStatus,
        memory: &MemorySnapshot,
        actions: &mut Vec<UiAction>,
    ) {
        let bar_frame = Frame::new()
            .fill(Color32::from_rgb(20, 24, 34))
            .stroke(Stroke::new(1.0, Color32::from_rgb(48, 56, 74)))
            .inner_margin(Margin::symmetric(10, 4));

        egui::Panel::top("ddtank_toolbar")
            .exact_size(TOOLBAR_HEIGHT as f32)
            .frame(bar_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    ui.label(
                        RichText::new("DDTank 4.1")
                            .strong()
                            .color(Color32::from_rgb(245, 195, 68)),
                    );

                    if let Some(sess) = session {
                        ui.separator();
                        ui.label(
                            RichText::new(format!("Tài khoản: {}", sess.username))
                                .color(Color32::from_rgb(220, 226, 238)),
                        );
                    }

                    ui.separator();
                    let status = snapshot_socket_status(socket_status);
                    let (dot_color, label) = match &status {
                        SocketStatus::ConnectedTcp { endpoint } => (
                            Color32::from_rgb(76, 217, 100),
                            format!("TCP {endpoint}"),
                        ),
                        SocketStatus::ConnectedWebSocket { .. } => (
                            Color32::from_rgb(64, 196, 255),
                            "WS (/socket)".to_string(),
                        ),
                        SocketStatus::Connecting { .. } => (
                            Color32::from_rgb(255, 204, 0),
                            "Đang kết nối...".to_string(),
                        ),
                        SocketStatus::Error { .. } => (
                            Color32::from_rgb(255, 92, 92),
                            "Mất kết nối".to_string(),
                        ),
                        SocketStatus::Idle => (
                            Color32::from_rgb(150, 158, 175),
                            "Chờ socket".to_string(),
                        ),
                    };
                    ui.label(RichText::new("●").color(dot_color));
                    ui.label(RichText::new(label).color(Color32::from_rgb(195, 204, 220)))
                        .on_hover_text(status.display_text());

                    ui.separator();
                    let ram_mb = memory.display_ram_mb();
                    let ram_color = if ram_mb >= 2048.0 {
                        Color32::from_rgb(255, 108, 108)
                    } else if ram_mb >= 1200.0 {
                        Color32::from_rgb(255, 204, 77)
                    } else {
                        Color32::from_rgb(156, 218, 178)
                    };
                    if ui
                        .button(RichText::new(format!("🧹 {}", memory.format_short())).color(ram_color))
                        .on_hover_text(memory.format_tooltip())
                        .clicked()
                    {
                        actions.push(UiAction::ReclaimMemory);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Đăng xuất").clicked() {
                            actions.push(UiAction::Logout);
                        }
                        if ui.button("Tải lại").clicked() {
                            actions.push(UiAction::ReloadGame);
                        }
                        if ui
                            .button("Toàn màn hình (F11)")
                            .on_hover_text("Nhấn F11 hoặc Esc để thoát toàn màn hình")
                            .clicked()
                        {
                            actions.push(UiAction::ToggleFullscreen);
                        }

                        let quality_label = format!("Đồ họa: {}", self.config.quality.label());
                        if ui
                            .button(quality_label)
                            .on_hover_text("Cao = 4x MSAA (tốn VRAM/RAM hơn), Trung bình = 2x MSAA, Thấp = 1x (nhẹ nhất)")
                            .clicked()
                        {
                            self.config.quality = self.config.quality.next();
                            self.config.save();
                            actions.push(UiAction::QualityChanged(self.config.quality));
                        }

                        ui.separator();

                        let mut vol_pct = (self.config.volume * 100.0).round();
                        let slider = egui::Slider::new(&mut vol_pct, 0.0..=100.0)
                            .show_value(true)
                            .suffix("%")
                            .clamping(egui::SliderClamping::Always);
                        if ui.add_sized([110.0, 18.0], slider).changed() {
                            self.config.volume = (vol_pct / 100.0).clamp(0.0, 1.0);
                            if self.config.volume > 0.0 {
                                self.config.muted = false;
                            }
                            self.config.save();
                            actions.push(UiAction::VolumeChanged(self.config.effective_volume()));
                        }

                        if ui
                            .button("🔄")
                            .on_hover_text("Reset thiết bị âm thanh (dùng khi rút/cắm tai nghe hoặc Bluetooth)")
                            .clicked()
                        {
                            actions.push(UiAction::ResetAudio);
                        }

                        let mute_btn = if self.config.muted || self.config.volume <= 0.001 {
                            "🔇"
                        } else {
                            "🔊"
                        };
                        if ui
                            .button(mute_btn)
                            .on_hover_text("Bật / tắt âm thanh (áp dụng cho cả nhạc nền & hiệu ứng)")
                            .clicked()
                        {
                            self.config.muted = !self.config.muted;
                            self.config.save();
                            actions.push(UiAction::VolumeChanged(self.config.effective_volume()));
                        }
                    });
                });
            });
    }

    fn show_login_screen(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let bg = Frame::new().fill(Color32::from_rgb(16, 20, 30));
        egui::CentralPanel::default().frame(bg).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(36.0);
                ui.label(
                    RichText::new("DDTank 4.1 (Gunny)")
                        .size(30.0)
                        .strong()
                        .color(Color32::from_rgb(245, 195, 68)),
                );
                ui.label(
                    RichText::new("Native Rust Launcher • Ruffle Core (wgpu + Auto TCP/WebSocket)")
                        .size(13.0)
                        .color(Color32::from_rgb(155, 168, 192)),
                );
                ui.add_space(22.0);

                let card = Frame::new()
                    .fill(Color32::from_rgb(26, 32, 46))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(62, 74, 98)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(22));

                card.show(ui, |ui| {
                    ui.set_width(460.0);
                    ui.spacing_mut().item_spacing.y = 10.0;

                    // Server selector + URL input
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Máy chủ (Tank.Web)").strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            egui::ComboBox::from_id_salt("saved_servers_combo")
                                .selected_text("Máy chủ đã lưu")
                                .show_ui(ui, |ui| {
                                    let servers = self.config.saved_servers.clone();
                                    for srv in servers {
                                        if ui
                                            .selectable_label(
                                                self.config.server_url == srv.url,
                                                format!("{} ({})", srv.name, srv.url),
                                            )
                                            .clicked()
                                        {
                                            self.config.server_url = srv.url;
                                        }
                                    }
                                });
                        });
                    });

                    ui.add(
                        egui::TextEdit::singleline(&mut self.config.server_url)
                            .desired_width(f32::INFINITY)
                            .hint_text("http://127.0.0.1:16200 hoặc https://game.example.com"),
                    );

                    // Transport mode selector
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Kết nối game:").strong());
                        for mode in [
                            TransportMode::Auto,
                            TransportMode::Tcp,
                            TransportMode::WebSocket,
                        ] {
                            ui.selectable_value(&mut self.config.transport, mode, mode.label());
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Mặc định Tự động: thử TCP trực tiếp (TCP_NODELAY), nếu bị chặn tường lửa sẽ tự chuyển sang WebSocket /socket/{port} qua cổng 16200.",
                        )
                        .size(11.5)
                        .color(Color32::from_rgb(142, 154, 178)),
                    );

                    ui.separator();

                    // Credentials
                    ui.label(RichText::new("Tài khoản").strong());
                    ui.add(
                        egui::TextEdit::singleline(&mut self.config.last_username)
                            .desired_width(f32::INFINITY)
                            .hint_text("Nhập tên đăng nhập"),
                    );

                    ui.label(RichText::new("Mật khẩu").strong());
                    let pass_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.password)
                            .password(true)
                            .desired_width(f32::INFINITY)
                            .hint_text("Nhập mật khẩu"),
                    );

                    let enter_pressed =
                        pass_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    // Volume preview
                    ui.horizontal(|ui| {
                        ui.label("Âm lượng mặc định:");
                        let mut vol_pct = (self.config.volume * 100.0).round();
                        if ui
                            .add(egui::Slider::new(&mut vol_pct, 0.0..=100.0).suffix("%"))
                            .changed()
                        {
                            self.config.volume = (vol_pct / 100.0).clamp(0.0, 1.0);
                        }
                    });

                    // Action buttons
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let can_submit = !self.busy
                            && !self.config.server_url.trim().is_empty()
                            && !self.config.last_username.trim().is_empty()
                            && !self.password.is_empty();

                        let login_btn = egui::Button::new(
                            RichText::new(if self.busy {
                                "Đang xử lý..."
                            } else {
                                "Đăng nhập & Chơi"
                            })
                            .strong()
                            .size(15.0)
                            .color(Color32::from_rgb(20, 20, 24)),
                        )
                        .fill(Color32::from_rgb(245, 195, 68))
                        .min_size(Vec2::new(220.0, 36.0));

                        if ui.add_enabled(can_submit, login_btn).clicked()
                            || (enter_pressed && can_submit)
                        {
                            self.config.remember_server(&self.config.server_url.clone());
                            self.config.save();
                            actions.push(UiAction::Login {
                                server_url: self.config.server_url.trim().to_string(),
                                username: self.config.last_username.trim().to_string(),
                                password: self.password.clone(),
                                transport: self.config.transport,
                            });
                        }

                        let reg_btn = egui::Button::new(
                            RichText::new("Đăng ký nhanh").size(14.0),
                        )
                        .min_size(Vec2::new(140.0, 36.0));

                        if ui.add_enabled(can_submit, reg_btn).clicked() {
                            self.config.remember_server(&self.config.server_url.clone());
                            self.config.save();
                            actions.push(UiAction::Register {
                                server_url: self.config.server_url.trim().to_string(),
                                username: self.config.last_username.trim().to_string(),
                                password: self.password.clone(),
                            });
                        }
                    });

                    // Notice / status banner
                    if let Some((kind, text)) = &self.notice {
                        ui.add_space(6.0);
                        let (fill, fg) = match kind {
                            NoticeKind::Info => (
                                Color32::from_rgb(32, 48, 72),
                                Color32::from_rgb(165, 210, 255),
                            ),
                            NoticeKind::Success => (
                                Color32::from_rgb(24, 58, 38),
                                Color32::from_rgb(130, 238, 165),
                            ),
                            NoticeKind::Error => (
                                Color32::from_rgb(72, 26, 30),
                                Color32::from_rgb(255, 160, 160),
                            ),
                        };
                        Frame::new()
                            .fill(fill)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(f32::INFINITY);
                                ui.label(RichText::new(text).color(fg));
                            });
                    }

                    // Advanced: Direct Loading.swf URL, Cache & Logs
                    ui.add_space(4.0);
                    ui.collapsing("Nâng cao: Cache tài nguyên, SWF trực tiếp & Log", |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .checkbox(
                                    &mut self.config.cache_enabled,
                                    "Cache tài nguyên /resource/ trên đĩa (tải nhanh hơn)",
                                )
                                .changed()
                            {
                                self.config.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Dung lượng cache: {}", self.cache_stats.format_human()))
                                    .size(11.5)
                                    .color(Color32::from_rgb(165, 178, 200)),
                            );
                            if ui.button("Xóa cache").clicked() {
                                actions.push(UiAction::ClearCache);
                            }
                        });
                        ui.label(
                            RichText::new(format!("Thư mục log: {}", crate::crash::log_dir().display()))
                                .size(11.0)
                                .color(Color32::from_rgb(135, 148, 170)),
                        );

                        ui.separator();
                        ui.label(RichText::new("Mở trực tiếp URL Loading.swf:").size(12.0));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.direct_swf_url)
                                .desired_width(f32::INFINITY)
                                .hint_text("http://127.0.0.1:16200/flash/Loading.swf?user=...&key=...&config=..."),
                        );
                        ui.horizontal(|ui| {
                            let ok = !self.busy && !self.direct_swf_url.trim().is_empty();
                            if ui.add_enabled(ok, egui::Button::new("Chạy SWF")).clicked() {
                                actions.push(UiAction::LaunchDirectSwf {
                                    swf_url: self.direct_swf_url.trim().to_string(),
                                    transport: self.config.transport,
                                });
                            }
                            ui.checkbox(&mut self.show_debug_ui, "Bật Ruffle Debug UI");
                        });
                    });
                });
            });
        });
    }
}
