use std::time::{Duration, Instant};

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};

use crate::audio::{self, Device, Flow};
use crate::launcher::{self, Config, Entry};
use crate::perf::{CpuSampler, GpuSampler, Rtss};
use crate::ui::{self, Action, CardData, Draft};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Hud,
    Card,
}

pub struct Overlay {
    mode: Mode,
    _hotkeys: GlobalHotKeyManager,
    toggle: HotKey,
    hotkey_label: String,
    opened_at: Instant,
    devices: Vec<Device>,
    capture: Vec<Device>,
    volume: f32,
    muted: bool,
    cpu: CpuSampler,
    gpu: GpuSampler,
    rtss: Rtss,
    cpu_pct: f32,
    gpu_pct: Option<f32>,
    fps: Option<f32>,
    frame_ms: Option<f32>,
    config: Config,
    draft: Option<Draft>,
    edit_mode: bool,
    elevated: bool,
    error: Option<String>,
    in_game: bool,
    last_poll: Instant,
    last_gpu: Instant,
    last_fps: Instant,
    last_audio: Instant,
    logged_logic: bool,
    logged_draw: bool,
    tray: Option<TrayState>,
    card_height: f32,
}

struct TrayState {
    _icon: tray_icon::TrayIcon,
    exit: muda::MenuId,
    open: muda::MenuId,
}

fn build_tray() -> Option<TrayState> {
    use muda::{Menu, MenuItem};

    let menu = Menu::new();
    let open = MenuItem::with_id("open", "열기", true, None);
    let exit = MenuItem::with_id("exit", "종료", true, None);
    let _ = menu.append(&open);
    let _ = menu.append(&exit);

    let icon = tray_icon::Icon::from_rgba(tray_icon_rgba(32), 32, 32).ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ovl — Win+G 대체 오버레이")
        .with_icon(icon)
        .build()
        .ok()?;

    Some(TrayState {
        _icon: tray,
        exit: exit.id().clone(),
        open: open.id().clone(),
    })
}

fn tray_icon_rgba(size: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let center = (size as f32 - 1.0) / 2.0;
    let radius = size as f32 * 0.46;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= radius {
                data.extend_from_slice(&[94, 234, 212, 255]);
            } else if distance <= radius + 1.0 {
                data.extend_from_slice(&[30, 90, 84, 255]);
            } else {
                data.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    data
}

impl Overlay {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        install_style(&cc.egui_ctx);

        let manager = GlobalHotKeyManager::new().expect("전역 단축키 관리자 생성 실패");
        let (toggle, hotkey_label) = register_toggle(&manager);

        let config = Config::load();
        let elevated = crate::elevation::is_elevated();
        if config.always_elevated && !elevated {
            crate::elevation::relaunch_elevated();
            std::process::exit(0);
        }

        // Anchor to the top-right of the primary monitor.
        let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32;
        cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            screen_width - ui::W - 24.0,
            24.0,
        )));
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::MousePassthrough(true));

        let (volume, muted) = audio::master_volume().unwrap_or((0.5, false));
        crate::log_line(&format!("hotkey={hotkey_label} elevated={elevated}"));

        Self {
            mode: Mode::Hud,
            _hotkeys: manager,
            toggle,
            hotkey_label,
            opened_at: Instant::now(),
            devices: audio::list_devices(Flow::Render),
            capture: audio::list_devices(Flow::Capture),
            volume,
            muted,
            cpu: CpuSampler::new(),
            gpu: GpuSampler::new(),
            rtss: Rtss::new(),
            cpu_pct: 0.0,
            gpu_pct: None,
            fps: None,
            frame_ms: None,
            config,
            draft: None,
            edit_mode: false,
            elevated,
            error: None,
            in_game: false,
            last_poll: Instant::now(),
            last_gpu: Instant::now(),
            last_fps: Instant::now(),
            last_audio: Instant::now(),
            logged_logic: false,
            logged_draw: false,
            tray: build_tray(),
            card_height: 0.0,
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = self.tray.as_ref() else {
            return;
        };
        let exit = tray.exit.clone();
        let open = tray.open.clone();

        while let Ok(event) = muda::MenuEvent::receiver().try_recv() {
            if event.id == exit {
                crate::log_line("tray exit");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if event.id == open {
                let next = if self.mode == Mode::Card {
                    Mode::Hud
                } else {
                    Mode::Card
                };
                self.set_mode(next, ctx);
            }
        }

        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
                let next = if self.mode == Mode::Card {
                    Mode::Hud
                } else {
                    Mode::Card
                };
                self.set_mode(next, ctx);
            }
        }
    }

    fn set_mode(&mut self, mode: Mode, ctx: &egui::Context) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.opened_at = Instant::now();
        if mode == Mode::Card {
            self.card_height = 0.0;
        }
        let height = if mode == Mode::Card {
            ui::H_CARD
        } else {
            ui::H_HUD
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            ui::W, height,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(
            mode == Mode::Hud,
        ));
        ctx.request_repaint();
    }

    fn refresh_audio(&mut self) {
        self.devices = audio::list_devices(Flow::Render);
        self.capture = audio::list_devices(Flow::Capture);
        if let Some((volume, muted)) = audio::master_volume() {
            self.volume = volume;
            self.muted = muted;
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_tray(ctx);
        let now = Instant::now();

        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.toggle.id() && event.state == HotKeyState::Pressed {
                crate::log_line("toggle");
                let next = if self.mode == Mode::Card {
                    Mode::Hud
                } else {
                    Mode::Card
                };
                self.set_mode(next, ctx);
            }
        }

        let mut refresh = false;
        if now.duration_since(self.last_poll) >= Duration::from_secs(1) {
            self.last_poll = now;
            self.in_game = crate::game::is_fullscreen_foreground();
            self.cpu_pct = self.cpu.percent();
            refresh = true;
        }

        if now.duration_since(self.last_gpu) >= Duration::from_secs(2) {
            self.last_gpu = now;
            self.gpu_pct = self.gpu.percent();
        }

        if now.duration_since(self.last_fps) >= Duration::from_secs(1) {
            self.last_fps = now;
            let pid = crate::game::foreground_pid();
            if let Some(frame) = self.rtss.sample(pid) {
                self.fps = Some(frame.fps).filter(|v| *v > 0.0);
                self.frame_ms = Some(frame.frame_ms).filter(|v| *v > 0.0);
            } else {
                self.fps = None;
                self.frame_ms = None;
            }
        }

        if now.duration_since(self.last_audio) >= Duration::from_secs(5) {
            self.last_audio = now;
            refresh = true;
        }

        if refresh {
            self.refresh_audio();
        }

        if self.mode == Mode::Card
            && self.draft.is_none()
            && self.opened_at.elapsed() > Duration::from_secs(6)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape)
                || i.pointer.hover_pos().is_none())
        {
            self.set_mode(Mode::Hud, ctx);
        }
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Close => self.set_mode(Mode::Hud, ctx),
            Action::SwitchDevice(_flow, id) => {
                crate::log_line(&format!("switch device -> {id}"));
                match audio::set_default_device(&id) {
                    Ok(()) => {
                        crate::log_line("switch device ok");
                        self.error = None;
                        self.refresh_audio();
                    }
                    Err(message) => {
                        crate::log_line(&format!("switch device failed: {message}"));
                        self.error = Some(message);
                    }
                }
            }
            Action::SetVolume(level) => {
                self.volume = level;
                audio::set_master_volume(level);
            }
            Action::ToggleMute => {
                self.muted = !self.muted;
                audio::set_mute(self.muted);
            }
            Action::Launch(index) => {
                if let Some(entry) = self.config.entries.get(index) {
                    if let Err(message) = launcher::launch(entry) {
                        self.error = Some(message);
                    }
                }
            }
            Action::AddEntry => {
                self.draft = Some(Draft::empty());
                self.edit_mode = false;
            }
            Action::EditEntry(index) => {
                if let Some(entry) = self.config.entries.get(index) {
                    self.draft = Some(Draft::from_entry(index, entry));
                }
            }
            Action::DeleteEntry(index) => {
                if index < self.config.entries.len() {
                    self.config.entries.remove(index);
                    self.config.save();
                }
            }
            Action::MoveEntry(index, delta) => {
                let target = index as isize + delta as isize;
                if target >= 0 && (target as usize) < self.config.entries.len() {
                    self.config.entries.swap(index, target as usize);
                    self.config.save();
                }
            }
            Action::SaveDraft => {
                if let Some(draft) = self.draft.take() {
                    if draft.target.trim().is_empty() {
                        self.error = Some("대상이 비어 있습니다".into());
                        self.draft = Some(draft);
                        return;
                    }
                    let id = match draft.index {
                        Some(index) => self
                            .config
                            .entries
                            .get(index)
                            .map(|entry| entry.id)
                            .unwrap_or_else(|| self.config.next_id()),
                        None => self.config.next_id(),
                    };
                    let entry = Entry {
                        id,
                        label: if draft.label.trim().is_empty() {
                            "이름 없음".into()
                        } else {
                            draft.label.trim().to_string()
                        },
                        icon: draft.icon,
                        target: draft.target.trim().to_string(),
                        args: draft.args,
                        workdir: draft.workdir,
                        run_as_admin: draft.run_as_admin,
                    };
                    match draft.index {
                        Some(index) if index < self.config.entries.len() => {
                            self.config.entries[index] = entry;
                        }
                        _ => self.config.entries.push(entry),
                    }
                    self.config.save();
                    self.error = None;
                }
            }
            Action::CancelDraft => self.draft = None,
            Action::ToggleEdit => {
                self.edit_mode = !self.edit_mode;
                self.draft = None;
            }
            Action::ToggleOnlyInGame(value) => {
                self.config.only_in_game = value;
                self.config.save();
            }
            Action::Elevate => {
                if crate::elevation::relaunch_elevated() {
                    std::process::exit(0);
                }
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let is_card = self.mode == Mode::Card;
        if !is_card && self.config.only_in_game && !self.in_game {
            // Nothing to paint: the window stays transparent and click-through.
            return;
        }
        if !self.logged_draw {
            self.logged_draw = true;
            crate::log_line(&format!(
                "draw rect={:?} card={is_card}",
                ui.max_rect()
            ));
        }
        let radius = if is_card { 14 } else { 17 };
        let fill = if is_card {
            ui::surface_card()
        } else {
            ui::surface_hud()
        };

        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(radius), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(radius),
            egui::Stroke::new(1.0, ui::stroke_color()),
            egui::StrokeKind::Inside,
        );

        let inner = if is_card {
            egui::Rect::from_min_size(
                rect.min + egui::vec2(14.0, 14.0),
                egui::vec2(rect.width() - 28.0, 1400.0),
            )
        } else {
            rect.shrink2(egui::vec2(14.0, 0.0))
        };
        let ctx = ui.ctx().clone();

        let mut actions = Vec::new();
        let mut draft = self.draft.take();
        let data = CardData {
            devices: &self.devices,
            capture: &self.capture,
            volume: self.volume,
            muted: self.muted,
            cpu: self.cpu_pct,
            gpu: self.gpu_pct,
            fps: self.fps,
            frame_ms: self.frame_ms,
            entries: &self.config.entries,
            error: self.error.as_deref(),
            elevated: self.elevated,
            edit_mode: self.edit_mode,
            only_in_game: self.config.only_in_game,
            in_game: self.in_game,
            hotkey: &self.hotkey_label,
        };

        let response = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            if is_card {
                ui::card(ui, &data, draft.as_mut(), &mut actions);
            } else {
                let device = self
                    .devices
                    .iter()
                    .find(|device| device.is_default)
                    .map(|device| device.name.as_str())
                    .unwrap_or("장치 없음");
                ui::hud(ui, device, self.cpu_pct, self.gpu_pct, self.fps);
            }
        });

        if is_card {
            let needed = (response.response.rect.height() + 28.0).clamp(ui::H_HUD, 1000.0);
            if (needed - self.card_height).abs() > 1.5 {
                self.card_height = needed;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    ui::W, needed,
                )));
            }
        } else {
            self.card_height = 0.0;
        }

        self.draft = draft;
        for action in actions {
            self.apply(action, &ctx);
        }
    }
}

impl eframe::App for Overlay {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.logged_logic {
            self.logged_logic = true;
            crate::log_line("logic first");
        }
        self.poll(ctx);
        let active = self.mode == Mode::Card || self.in_game || !self.config.only_in_game;
        ctx.request_repaint_after(Duration::from_millis(if active { 250 } else { 1000 }));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

fn register_toggle(manager: &GlobalHotKeyManager) -> (HotKey, String) {
    let candidates: [(Modifiers, Code, &str); 4] = [
        (Modifiers::META, Code::KeyG, "Win+G"),
        (Modifiers::META | Modifiers::ALT, Code::KeyG, "Win+Alt+G"),
        (Modifiers::ALT, Code::KeyG, "Alt+G"),
        (Modifiers::CONTROL | Modifiers::ALT, Code::KeyG, "Ctrl+Alt+G"),
    ];
    for (modifiers, code, label) in candidates {
        let hotkey = HotKey::new(Some(modifiers), code);
        if manager.register(hotkey).is_ok() {
            return (hotkey, label.to_string());
        }
    }
    panic!("전역 단축키를 하나도 등록하지 못했습니다");
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for path in [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        fonts.font_data.insert(
            "system".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "system".to_owned());
        }
        break;
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.visuals.panel_fill = egui::Color32::TRANSPARENT;
        style.visuals.window_fill = egui::Color32::TRANSPARENT;
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(7.0, 3.0);
    });
}
