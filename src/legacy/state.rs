//! 오버레이 상태: 장치/볼륨/점유율/설정. egui 없이 동작하는 데이터 계층.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;

use crate::audio::{self, Device, Flow};
use crate::launcher::Config;
use crate::perf::{CpuSampler, GpuSampler, Memory};

/// 카드에서 발생한 사용자 동작. 그리기 단계가 적중 영역과 함께 기록한다.
#[derive(Clone)]
pub enum Act {
    Hide,
    Switch(Flow, String),
    HideDevice(Flow, String),
    Unhide(Flow, String),
    UnhideAll,
    ToggleHidden,
    SetVolume(f32),
    SetMicVolume(f32),
    ToggleMute,
    ToggleMicMute,
    ApplyPreset(usize),
    Launch(usize),
    AddEntry,
    AddPreset,
    EditEntry(usize),
    EditPreset(usize),
    DeleteEntry(usize),
    DeletePreset(usize),
    MoveEntry(usize, i32),
    MovePreset(usize, i32),
}

#[derive(Clone, Copy)]
pub enum Tile {
    Preset(usize),
    Entry(usize),
}

#[derive(Clone)]
pub struct Hit {
    pub rect: RECT,
    pub act: Act,
}

pub struct App {
    pub devices: Vec<Device>,
    pub capture: Vec<Device>,
    pub hidden: Vec<Device>,
    pub hidden_render: Vec<Device>,
    pub show_hidden: bool,
    pub volume: f32,
    pub muted: bool,
    pub mic_volume: f32,
    pub mic_muted: bool,
    pub cpu_pct: f32,
    pub gpu_pct: Option<f32>,
    pub ram: Option<Memory>,
    pub config: Config,
    pub error: Option<String>,
    pub hotkey: String,
    pub hits: Vec<Hit>,
    /// 타일 영역과 대상. 우클릭 메뉴가 사용한다.
    pub tiles: Vec<(RECT, Tile)>,
    /// [재생, 녹음] 볼륨 홈의 화면 좌표.
    pub track: [Option<RECT>; 2],
    /// 누르고 있는 버튼 영역. 눌림 표현과 실제 동작 시점을 맞춘다.
    pub pressed: Option<RECT>,
    /// 마지막 마우스 위치(클라이언트 좌표). 호버 표현용.
    pub cursor: Option<(i32, i32)>,
    pub needed_h: i32,
    pub card_h: i32,
    cpu: CpuSampler,
    gpu: GpuSampler,
    last_cpu: Instant,
    last_gpu: Instant,
    last_audio: Instant,
}

impl App {
    pub fn new(hotkey: String) -> Self {
        let (volume, muted) = audio::volume(Flow::Render).unwrap_or((0.5, false));
        let (mic_volume, mic_muted) = audio::volume(Flow::Capture).unwrap_or((0.5, false));
        let mut app = Self {
            devices: Vec::new(),
            capture: Vec::new(),
            hidden: Vec::new(),
            hidden_render: Vec::new(),
            show_hidden: false,
            volume,
            muted,
            mic_volume,
            mic_muted,
            cpu_pct: 0.0,
            gpu_pct: None,
            ram: None,
            config: Config::load(),
            error: None,
            hotkey,
            hits: Vec::new(),
            tiles: Vec::new(),
            track: [None; 2],
            pressed: None,
            cursor: None,
            needed_h: 0,
            card_h: 0,
            cpu: CpuSampler::new(),
            gpu: GpuSampler::new(),
            last_cpu: Instant::now() - Duration::from_secs(10),
            last_gpu: Instant::now() - Duration::from_secs(10),
            last_audio: Instant::now() - Duration::from_secs(10),
        };
        app.refresh_audio();
        app
    }

    /// 1초 주기 폴링. 다시 그려야 하면 true.
    pub fn poll(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;

        if now.duration_since(self.last_cpu) >= Duration::from_secs(1) {
            self.last_cpu = now;
            self.cpu_pct = self.cpu.percent();
            changed = true;
        }

        if now.duration_since(self.last_gpu) >= Duration::from_secs(2) {
            self.last_gpu = now;
            self.gpu_pct = self.gpu.percent();
            self.ram = crate::perf::memory();
            changed = true;
        }

        if now.duration_since(self.last_audio) >= Duration::from_secs(5) {
            self.last_audio = now;
            self.refresh_audio();
            changed = true;
        }

        changed
    }

    pub fn refresh_audio(&mut self) {
        let all_render = audio::list_devices(Flow::Render);
        self.hidden_render = all_render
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
        self.hidden = all_capture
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

    pub fn set_volume(&mut self, flow: Flow, level: f32) {
        let level = level.clamp(0.0, 1.0);
        match flow {
            Flow::Render => {
                self.volume = level;
                audio::set_volume(Flow::Render, level);
            }
            Flow::Capture => {
                self.mic_volume = level;
                audio::set_volume(Flow::Capture, level);
            }
        }
    }

    pub fn apply(&mut self, act: Act) -> bool {
        match act {
            Act::Hide => return false,
            Act::Switch(flow, id) => match audio::set_default_device(&id) {
                Ok(()) => {
                    self.error = None;
                    self.refresh_audio();
                }
                Err(message) => {
                    crate::log_line(&format!("switch device failed: {message}"));
                    self.error = Some(message);
                }
            },
            Act::HideDevice(flow, id) => {
                let list = match flow {
                    Flow::Render => &mut self.config.hidden_render,
                    Flow::Capture => &mut self.config.hidden_capture,
                };
                if !list.contains(&id) {
                    list.push(id);
                    self.config.save();
                    self.refresh_audio();
                }
            }
            Act::Unhide(flow, id) => {
                let list = match flow {
                    Flow::Render => &mut self.config.hidden_render,
                    Flow::Capture => &mut self.config.hidden_capture,
                };
                list.retain(|value| *value != id);
                self.config.save();
                self.refresh_audio();
            }
            Act::UnhideAll => {
                self.config.hidden_render.clear();
                self.config.hidden_capture.clear();
                self.config.save();
                self.refresh_audio();
            }
            Act::ToggleHidden => self.show_hidden = !self.show_hidden,
            Act::SetVolume(level) => self.set_volume(Flow::Render, level),
            Act::SetMicVolume(level) => self.set_volume(Flow::Capture, level),
            Act::ToggleMute => {
                self.muted = !self.muted;
                audio::set_mute(Flow::Render, self.muted);
            }
            Act::ToggleMicMute => {
                self.mic_muted = !self.mic_muted;
                audio::set_mute(Flow::Capture, self.mic_muted);
            }
            Act::ApplyPreset(index) => {
                let Some(preset) = self.config.presets.get(index).cloned() else {
                    return true;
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
                    Some(format!(
                        "프리셋 '{}' — {}",
                        preset.name,
                        problems.join(" / ")
                    ))
                };
            }
            Act::Launch(index) => {
                if let Some(entry) = self.config.entries.get(index) {
                    if let Err(message) = crate::launcher::launch(entry) {
                        self.error = Some(message);
                    }
                }
            }
            Act::AddEntry | Act::AddPreset | Act::EditEntry(_) | Act::EditPreset(_) => {}
            Act::DeleteEntry(index) => {
                if index < self.config.entries.len() {
                    self.config.entries.remove(index);
                    self.config.save();
                }
            }
            Act::DeletePreset(index) => {
                if index < self.config.presets.len() {
                    self.config.presets.remove(index);
                    self.config.save();
                }
            }
            Act::MoveEntry(index, delta) => {
                let target = index as isize + delta as isize;
                if target >= 0 && (target as usize) < self.config.entries.len() {
                    self.config.entries.swap(index, target as usize);
                    self.config.save();
                }
            }
            Act::MovePreset(index, delta) => {
                let target = index as isize + delta as isize;
                if target >= 0 && (target as usize) < self.config.presets.len() {
                    self.config.presets.swap(index, target as usize);
                    self.config.save();
                }
            }
        }
        true
    }
}
