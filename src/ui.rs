use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};

use crate::audio::{Device, Flow};
use crate::launcher::Entry;

pub const W: f32 = 340.0;
pub const H_HUD: f32 = 34.0;
pub const H_CARD: f32 = 436.0;

pub fn accent() -> Color32 {
    Color32::from_rgb(94, 234, 212)
}
pub fn text() -> Color32 {
    Color32::from_rgb(232, 234, 238)
}
pub fn dim() -> Color32 {
    Color32::from_rgb(148, 156, 168)
}
pub fn stroke_color() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
}
pub fn track() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
}
pub fn danger() -> Color32 {
    Color32::from_rgb(248, 113, 113)
}
pub fn surface_hud() -> Color32 {
    Color32::from_rgba_unmultiplied(14, 16, 21, 226)
}
pub fn surface_card() -> Color32 {
    Color32::from_rgba_unmultiplied(14, 16, 21, 240)
}
pub fn selected_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(94, 234, 212, 26)
}

pub fn hud_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(surface_hud())
        .stroke(Stroke::new(1.0, stroke_color()))
        .corner_radius(CornerRadius::same(17))
        .inner_margin(Margin::symmetric(14, 0))
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(surface_card())
        .stroke(Stroke::new(1.0, stroke_color()))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
}

pub enum Action {
    Close,
    SwitchDevice(Flow, String),
    SetVolume(f32),
    ToggleMute,
    Launch(usize),
    AddEntry,
    EditEntry(usize),
    DeleteEntry(usize),
    MoveEntry(usize, i32),
    SaveDraft,
    CancelDraft,
    ToggleEdit,
    ToggleOnlyInGame(bool),
    Elevate,
}

pub struct Draft {
    pub index: Option<usize>,
    pub label: String,
    pub icon: String,
    pub target: String,
    pub args: String,
    pub workdir: String,
    pub run_as_admin: bool,
}

impl Draft {
    pub fn empty() -> Self {
        Self {
            index: None,
            label: String::new(),
            icon: "▶".into(),
            target: String::new(),
            args: String::new(),
            workdir: String::new(),
            run_as_admin: false,
        }
    }

    pub fn from_entry(index: usize, entry: &Entry) -> Self {
        Self {
            index: Some(index),
            label: entry.label.clone(),
            icon: entry.icon.clone(),
            target: entry.target.clone(),
            args: entry.args.clone(),
            workdir: entry.workdir.clone(),
            run_as_admin: entry.run_as_admin,
        }
    }
}

pub struct CardData<'a> {
    pub devices: &'a [Device],
    pub capture: &'a [Device],
    pub volume: f32,
    pub muted: bool,
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub fps: Option<f32>,
    pub frame_ms: Option<f32>,
    pub entries: &'a [Entry],
    pub error: Option<&'a str>,
    pub elevated: bool,
    pub edit_mode: bool,
    pub only_in_game: bool,
    pub in_game: bool,
    pub hotkey: &'a str,
}

fn short(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn metrics_line(cpu: f32, gpu: Option<f32>, fps: Option<f32>) -> String {
    let gpu = match gpu {
        Some(v) => format!("{v:.0}%"),
        None => "—".into(),
    };
    let fps = match fps {
        Some(v) => format!("{v:.0}"),
        None => "—".into(),
    };
    format!("CPU {cpu:.0}%  GPU {gpu}  {fps} FPS")
}

pub fn hud(ui: &mut egui::Ui, device: &str, cpu: f32, gpu: Option<f32>, fps: Option<f32>) {
    ui.horizontal_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.0, accent());
        ui.label(RichText::new(short(device, 16)).size(11.5).color(text()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(metrics_line(cpu, gpu, fps))
                    .size(10.5)
                    .color(dim())
                    .monospace(),
            );
        });
    });
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(1.0);
    ui.label(RichText::new(title).size(9.5).color(dim()));
}

fn device_row(ui: &mut egui::Ui, name: &str, selected: bool) -> bool {
    let label = RichText::new(short(name, 34))
        .size(11.5)
        .color(if selected { accent() } else { text() });
    let mut button = egui::Button::new(label)
        .min_size(Vec2::new(ui.available_width(), 21.0))
        .frame(selected)
        .corner_radius(CornerRadius::same(8));
    if selected {
        button = button.fill(selected_bg()).stroke(Stroke::NONE);
    }
    ui.add(button).clicked()
}

fn meter(ui: &mut egui::Ui, label: &str, value: Option<f32>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.5).color(dim()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let shown = match value {
                Some(v) => format!("{v:.0}%"),
                None => "—".into(),
            };
            ui.label(RichText::new(shown).size(10.5).color(text()).monospace());
        });
    });
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 3.0),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), track());
    if let Some(value) = value {
        let width = rect.width() * (value / 100.0).clamp(0.0, 1.0);
        let filled = egui::Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
        ui.painter()
            .rect_filled(filled, CornerRadius::same(2), accent());
    }
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(RichText::new(label).size(9.5).color(dim()));
    ui.add_sized(
        Vec2::new(ui.available_width(), 22.0),
        egui::TextEdit::singleline(value).hint_text(hint),
    );
}

pub fn card(
    ui: &mut egui::Ui,
    data: &CardData<'_>,
    draft: Option<&mut Draft>,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("OVL").size(11.0).color(dim()).strong());
        if data.elevated {
            ui.label(RichText::new("관리자").size(9.5).color(accent()));
        }
        ui.label(
            RichText::new(data.hotkey)
                .size(9.5)
                .color(Color32::from_rgb(112, 120, 132)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("✕").size(11.0).color(dim()))
                        .frame(false)
                        .min_size(Vec2::new(18.0, 18.0)),
                )
                .clicked()
            {
                actions.push(Action::Close);
            }
        });
    });

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(message) = data.error {
                ui.add_space(2.0);
                ui.label(RichText::new(message).size(10.0).color(danger()));
            }

            section(ui, "오디오");
            for device in data.devices.iter().take(6) {
                if device_row(ui, &device.name, device.is_default) && !device.is_default {
                    actions.push(Action::SwitchDevice(Flow::Render, device.id.clone()));
                }
            }
            if !data.capture.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new("녹음").size(9.5).color(dim()));
                for device in data.capture.iter().take(4) {
                    if device_row(ui, &device.name, device.is_default) && !device.is_default {
                        actions.push(Action::SwitchDevice(Flow::Capture, device.id.clone()));
                    }
                }
            }

            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("볼륨").size(10.5).color(dim()));
                let mut volume = data.volume;
                if ui
                    .add(
                        egui::Slider::new(&mut volume, 0.0..=1.0)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .changed()
                {
                    actions.push(Action::SetVolume(volume));
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if data.muted { "음소거" } else { "소리" })
                                .size(9.5)
                                .color(if data.muted { danger() } else { dim() }),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    actions.push(Action::ToggleMute);
                }
            });

            section(ui, "점유율");
            meter(ui, "CPU", Some(data.cpu));
            ui.add_space(2.0);
            meter(ui, "GPU", data.gpu);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("FPS").size(10.5).color(dim()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fps = data
                        .fps
                        .map(|v| format!("{v:.0}"))
                        .unwrap_or_else(|| "—".into());
                    let frame = data
                        .frame_ms
                        .map(|v| format!(" · {v:.1}ms"))
                        .unwrap_or_default();
                    ui.label(
                        RichText::new(format!("{fps}{frame}"))
                            .size(10.5)
                            .color(text())
                            .monospace(),
                    );
                });
            });

            section(ui, "런처");
            ui.horizontal_wrapped(|ui| {
                for (index, entry) in data.entries.iter().enumerate() {
                    let label = format!(
                        "{}\n{}",
                        if entry.icon.is_empty() {
                            "▶"
                        } else {
                            &entry.icon
                        },
                        short(&entry.label, 9)
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(10.0).color(text()))
                                .min_size(Vec2::new(62.0, 46.0))
                                .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        actions.push(Action::Launch(index));
                    }
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("+").size(16.0).color(dim()))
                            .min_size(Vec2::new(62.0, 46.0))
                            .corner_radius(CornerRadius::same(10)),
                    )
                    .clicked()
                {
                    actions.push(Action::AddEntry);
                }
            });

            if !data.entries.is_empty() {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if data.edit_mode { "편집 완료" } else { "편집" })
                                    .size(9.5)
                                    .color(dim()),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        actions.push(Action::ToggleEdit);
                    }
                });
            }

            if data.edit_mode {
                for (index, entry) in data.entries.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} {}", entry.icon, short(&entry.label, 14)))
                                .size(10.0)
                                .color(text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("✕").clicked() {
                                actions.push(Action::DeleteEntry(index));
                            }
                            if ui.small_button("✎").clicked() {
                                actions.push(Action::EditEntry(index));
                            }
                            if ui.small_button("▼").clicked() {
                                actions.push(Action::MoveEntry(index, 1));
                            }
                            if ui.small_button("▲").clicked() {
                                actions.push(Action::MoveEntry(index, -1));
                            }
                        });
                    });
                }
            }

            if let Some(draft) = draft {
                ui.add_space(4.0);
                ui.separator();
                ui.label(
                    RichText::new(if draft.index.is_some() { "위젯 수정" } else { "위젯 추가" })
                        .size(10.5)
                        .color(accent()),
                );
                field(ui, "이름", &mut draft.label, "Discord");
                field(ui, "아이콘", &mut draft.icon, "🎮 또는 한 글자");
                field(ui, "대상", &mut draft.target, "discord:// 또는 C:\\...\\game.exe");
                field(ui, "인자", &mut draft.args, "(선택)");
                field(ui, "작업 폴더", &mut draft.workdir, "(선택)");
                ui.checkbox(
                    &mut draft.run_as_admin,
                    RichText::new("관리자 권한으로 실행").size(10.0),
                );
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("저장").size(10.5)).clicked() {
                        actions.push(Action::SaveDraft);
                    }
                    if ui.button(RichText::new("취소").size(10.5)).clicked() {
                        actions.push(Action::CancelDraft);
                    }
                });
            }

            ui.add_space(4.0);
            ui.separator();
            ui.horizontal(|ui| {
                let mut only = data.only_in_game;
                if ui
                    .checkbox(
                        &mut only,
                        RichText::new("게임 중에만 표시").size(10.0).color(dim()),
                    )
                    .changed()
                {
                    actions.push(Action::ToggleOnlyInGame(only));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !data.elevated
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("관리자로 재시작").size(9.5).color(dim()),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        actions.push(Action::Elevate);
                    }
                });
            });
        });
}
