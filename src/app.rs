use std::time::{Duration, Instant};

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};

use crate::audio::{self, Device, Flow};
use crate::launcher::{self, Config, Entry, Preset};
use crate::perf::{CpuSampler, GpuSampler};
use crate::ui::{self, Action, CardData, Draft, PresetDraft};

pub struct Overlay {
    visible: bool,
    _hotkeys: GlobalHotKeyManager,
    toggle: HotKey,
    hotkey_label: String,
    opened_at: Instant,
    devices: Vec<Device>,
    capture: Vec<Device>,
    volume: f32,
    muted: bool,
    mic_volume: f32,
    mic_muted: bool,
    cpu: CpuSampler,
    gpu: GpuSampler,
    cpu_pct: f32,
    gpu_pct: Option<f32>,
    ram: Option<crate::perf::Memory>,
    config: Config,
    draft: Option<Draft>,
    preset_draft: Option<PresetDraft>,
    preset_edit: bool,
    edit_mode: bool,
    hidden_devices: Vec<Device>,
    hidden_render_devices: Vec<Device>,
    show_hidden: bool,
    error: Option<String>,
    last_poll: Instant,
    last_gpu: Instant,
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

        // Anchor to the top-right of the primary monitor.
        let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32;
        cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            screen_width - ui::W - 24.0,
            24.0,
        )));
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::MousePassthrough(true));

        let (volume, muted) = audio::volume(Flow::Render).unwrap_or((0.5, false));
        let (mic_volume, mic_muted) = audio::volume(Flow::Capture).unwrap_or((0.5, false));
        crate::log_line(&format!("hotkey={hotkey_label}"));

        Self {
            visible: false,
            _hotkeys: manager,
            toggle,
            hotkey_label,
            opened_at: Instant::now(),
            devices: audio::list_devices(Flow::Render),
            capture: audio::list_devices(Flow::Capture),
            volume,
            muted,
            mic_volume,
            mic_muted,
            cpu: CpuSampler::new(),
            gpu: GpuSampler::new(),
            cpu_pct: 0.0,
            gpu_pct: None,
            ram: None,
            config,
            draft: None,
            preset_draft: None,
            preset_edit: false,
            edit_mode: false,
            hidden_devices: Vec::new(),
            hidden_render_devices: Vec::new(),
            show_hidden: false,
            error: None,
            last_poll: Instant::now(),
            last_gpu: Instant::now(),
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
                self.set_visible(!self.visible, ctx);
            }
        }

        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
                self.set_visible(!self.visible, ctx);
            }
        }
    }

    fn set_visible(&mut self, visible: bool, ctx: &egui::Context) {
        if self.visible == visible {
            return;
        }
        crate::log_line(&format!("visible={visible}"));
        self.visible = visible;
        self.opened_at = Instant::now();
        self.card_height = 0.0;
        crate::show_window(visible);
        if visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!visible));
        ctx.request_repaint();
    }

    fn refresh_audio(&mut self) {
        let all_render = audio::list_devices(Flow::Render);
        self.hidden_render_devices = all_render
            .iter()
            .filter(|device| self.config.hidden_render.contains(&device.id))
            .cloned()
            .collect();
        let mut render: Vec<Device> = all_render
            .iter()
            .filter(|device| !self.config.hidden_render.contains(&device.id))
            .cloned()
            .collect();
        if let Some(default) = all_render.iter().find(|device| device.is_default) {
            if self.config.hidden_render.contains(&default.id) {
                render.insert(
                    0,
                    Device {
                        id: default.id.clone(),
                        name: "숨겨진 장치".into(),
                        is_default: true,
                    },
                );
            }
        }
        self.devices = render;

        let all_capture = audio::list_devices(Flow::Capture);
        self.hidden_devices = all_capture
            .iter()
            .filter(|device| self.config.hidden_capture.contains(&device.id))
            .cloned()
            .collect();
        let mut capture: Vec<Device> = all_capture
            .iter()
            .filter(|device| !self.config.hidden_capture.contains(&device.id))
            .cloned()
            .collect();
        if let Some(default) = all_capture.iter().find(|device| device.is_default) {
            if self.config.hidden_capture.contains(&default.id) {
                capture.insert(
                    0,
                    Device {
                        id: default.id.clone(),
                        name: "숨겨진 장치".into(),
                        is_default: true,
                    },
                );
            }
        }
        self.capture = capture;

        if let Some((volume, muted)) = audio::volume(Flow::Render) {
            self.volume = volume;
            self.muted = muted;
        }
        if let Some((volume, muted)) = audio::volume(Flow::Capture) {
            self.mic_volume = volume;
            self.mic_muted = muted;
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_tray(ctx);
        let now = Instant::now();

        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.toggle.id() && event.state == HotKeyState::Pressed {
                crate::log_line("toggle");
                self.set_visible(!self.visible, ctx);
            }
        }

        if crate::hook::PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
            crate::log_line("toggle (hook)");
            self.set_visible(!self.visible, ctx);
        }

        if now.duration_since(self.last_poll) >= Duration::from_secs(1) {
            self.last_poll = now;
            self.cpu_pct = self.cpu.percent();
        }

        let gpu_interval = if self.visible { 3 } else { 10 };
        if now.duration_since(self.last_gpu) >= Duration::from_secs(gpu_interval) {
            self.last_gpu = now;
            self.gpu_pct = self.gpu.percent();
            self.ram = crate::perf::memory();
        }

        let audio_interval = if self.visible { 5 } else { 30 };
        if now.duration_since(self.last_audio) >= Duration::from_secs(audio_interval) {
            self.last_audio = now;
            self.refresh_audio();
        }

        if self.visible && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.draft.is_some() {
                self.draft = None;
            } else if self.preset_draft.is_some() {
                self.preset_draft = None;
            } else {
                self.set_visible(false, ctx);
            }
        }
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Close => self.set_visible(false, ctx),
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
                audio::set_volume(Flow::Render, level);
            }
            Action::ToggleMute => {
                self.muted = !self.muted;
                audio::set_mute(Flow::Render, self.muted);
            }
            Action::SetMicVolume(level) => {
                self.mic_volume = level;
                audio::set_volume(Flow::Capture, level);
            }
            Action::ToggleMicMute => {
                self.mic_muted = !self.mic_muted;
                audio::set_mute(Flow::Capture, self.mic_muted);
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
            Action::BrowseTarget => {
                if let Some(path) = launcher::pick_file() {
                    if let Some(draft) = self.draft.as_mut() {
                        draft.target = path;
                    }
                }
            }
            Action::BrowseIcon => {
                if let Some(path) = launcher::pick_icon() {
                    if let Some(draft) = self.draft.as_mut() {
                        draft.icon = path.clone();
                    }
                    if let Some(draft) = self.preset_draft.as_mut() {
                        draft.icon = path;
                    }
                }
            }
            Action::HideCapture(id) => {
                if !self.config.hidden_capture.contains(&id) {
                    self.config.hidden_capture.push(id);
                    self.config.save();
                    self.refresh_audio();
                }
            }
            Action::UnhideCapture(id) => {
                self.config.hidden_capture.retain(|value| *value != id);
                self.config.save();
                self.refresh_audio();
            }
            Action::HideRender(id) => {
                if !self.config.hidden_render.contains(&id) {
                    self.config.hidden_render.push(id);
                    self.config.save();
                    self.refresh_audio();
                }
            }
            Action::UnhideRender(id) => {
                self.config.hidden_render.retain(|value| *value != id);
                self.config.save();
                self.refresh_audio();
            }
            Action::UnhideAll => {
                self.config.hidden_capture.clear();
                self.config.hidden_render.clear();
                self.config.save();
                self.refresh_audio();
            }
            Action::ToggleHiddenPanel => {
                self.show_hidden = !self.show_hidden;
            }
            Action::ApplyPreset(index) => {
                let Some(preset) = self.config.presets.get(index).cloned() else {
                    return;
                };
                let mut problems: Vec<String> = Vec::new();

                if let Some(id) = preset.render.clone() {
                    let all = audio::list_devices(Flow::Render);
                    let name = all
                        .iter()
                        .find(|device| device.id == id)
                        .map(|device| device.name.clone())
                        .unwrap_or_else(|| preset.render_name.clone());
                    if all.iter().any(|device| device.id == id) {
                        if let Err(message) = audio::set_default_device(&id) {
                            problems.push(format!("재생 {name}: {message}"));
                        }
                    } else {
                        problems.push(format!("재생 장치 오프라인 ({name})"));
                    }
                }

                if let Some(id) = preset.capture.clone() {
                    let all = audio::list_devices(Flow::Capture);
                    let name = all
                        .iter()
                        .find(|device| device.id == id)
                        .map(|device| device.name.clone())
                        .unwrap_or_else(|| preset.capture_name.clone());
                    if all.iter().any(|device| device.id == id) {
                        if let Err(message) = audio::set_default_device(&id) {
                            problems.push(format!("녹음 {name}: {message}"));
                        }
                    } else {
                        problems.push(format!("녹음 장치 오프라인 ({name})"));
                    }
                }

                self.refresh_audio();
                self.error = if problems.is_empty() {
                    None
                } else {
                    Some(format!("프리셋 '{}' — {}", preset.name, problems.join(" / ")))
                };
            }
            Action::AddPreset => {
                self.preset_draft = Some(PresetDraft::empty());
                self.preset_edit = false;
            }
            Action::EditPreset(index) => {
                if let Some(preset) = self.config.presets.get(index) {
                    self.preset_draft = Some(PresetDraft::from_preset(index, preset));
                }
            }
            Action::DeletePreset(index) => {
                if index < self.config.presets.len() {
                    self.config.presets.remove(index);
                    self.config.save();
                }
            }
            Action::SavePreset => {
                if let Some(draft) = self.preset_draft.take() {
                    if draft.name.trim().is_empty() {
                        self.error = Some("프리셋 이름이 비어 있습니다".into());
                        self.preset_draft = Some(draft);
                        return;
                    }
                    let render_name = draft
                        .render
                        .as_ref()
                        .map(|id| {
                            audio::list_devices(Flow::Render)
                                .into_iter()
                                .find(|device| &device.id == id)
                                .map(|device| device.name)
                                .unwrap_or_else(|| "오프라인".into())
                        })
                        .unwrap_or_default();
                    let capture_name = draft
                        .capture
                        .as_ref()
                        .map(|id| {
                            audio::list_devices(Flow::Capture)
                                .into_iter()
                                .find(|device| &device.id == id)
                                .map(|device| device.name)
                                .unwrap_or_else(|| "오프라인".into())
                        })
                        .unwrap_or_default();

                    let id = draft.index
                        .and_then(|index| self.config.presets.get(index))
                        .map(|preset| preset.id)
                        .unwrap_or_else(|| {
                            self.config.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1
                        });
                    let preset = Preset {
                        id,
                        name: draft.name.trim().to_string(),
                        icon: draft.icon,
                        render: draft.render,
                        render_name,
                        capture: draft.capture,
                        capture_name,
                    };
                    match draft.index {
                        Some(index) if index < self.config.presets.len() => {
                            self.config.presets[index] = preset;
                        }
                        _ => self.config.presets.push(preset),
                    }
                    self.config.save();
                    self.error = None;
                }
            }
            Action::CancelPreset => self.preset_draft = None,
            Action::TogglePresetEdit => {
                self.preset_edit = !self.preset_edit;
                self.preset_draft = None;
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        if !self.visible {
            return;
        }
        if !self.logged_draw {
            self.logged_draw = true;
            crate::log_line(&format!("draw rect={:?}", ui.max_rect()));
        }

        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(14), ui::surface_card());
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(14),
            egui::Stroke::new(1.0, ui::stroke_color()),
            egui::StrokeKind::Inside,
        );

        let ctx = ui.ctx().clone();
        let max_h = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
            ) as f32
        } - 48.0;

        let mut actions = Vec::new();
        let mut draft = self.draft.take();
        let mut preset_draft = self.preset_draft.take();
        let data = CardData {
            devices: &self.devices,
            capture: &self.capture,
            hidden: &self.hidden_devices,
            hidden_render: &self.hidden_render_devices,
            show_hidden: self.show_hidden,
            presets: &self.config.presets,
            preset_edit: self.preset_edit,
            volume: self.volume,
            muted: self.muted,
            mic_volume: self.mic_volume,
            mic_muted: self.mic_muted,
            cpu: self.cpu_pct,
            gpu: self.gpu_pct,
            ram: self.ram,
            entries: &self.config.entries,
            error: self.error.as_deref(),
            edit_mode: self.edit_mode,
            hotkey: &self.hotkey_label,
        };

        // Content normally fits the screen; when a form makes it taller, scroll instead of clipping.
        let response = egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .max_height(max_h - 28.0)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui::card(ui, &data, draft.as_mut(), preset_draft.as_mut(), &mut actions);
                    });
            });

        let needed = (response.content_size.y + 32.0).clamp(ui::H_HUD, max_h);
        if (needed - self.card_height).abs() > 1.5 {
            self.card_height = needed;
            crate::log_line(&format!("resize to {needed}"));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                ui::W, needed,
            )));
        }

        self.draft = draft;
        self.preset_draft = preset_draft;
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
        ctx.request_repaint_after(Duration::from_millis(if self.visible { 100 } else { 200 }));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

fn register_toggle(manager: &GlobalHotKeyManager) -> (HotKey, String) {
    let win_g = HotKey::new(Some(Modifiers::META), Code::KeyG);
    if manager.register(win_g).is_ok() {
        return (win_g, "Win+G".to_string());
    }

    // The shell still owns Win+G (Game Bar remnant), so claim it with a low-level hook.
    crate::hook::install();
    crate::log_line("win+g claimed by hook");
    (win_g, "Win+G".to_string())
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
    fonts.font_data.insert(
        "fluent".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/FluentSystemIcons-Regular.ttf"
        ))),
    );
    fonts.families.insert(
        egui::FontFamily::Name("icons".into()),
        vec!["fluent".to_owned()],
    );
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = crate::ui::surface_card();
        style.visuals.window_fill = crate::ui::surface_card();
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
    });
}
