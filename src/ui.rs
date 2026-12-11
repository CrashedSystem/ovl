use egui::{Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, RichText, Stroke, Vec2};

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
pub fn surface_card() -> Color32 {
    Color32::from_rgba_unmultiplied(14, 16, 21, 240)
}
pub fn selected_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(94, 234, 212, 26)
}

pub const ICON_CLOSE: &str = "\u{F36A}";
pub const ICON_UP: &str = "\u{F2B7}";
pub const ICON_DOWN: &str = "\u{F2A4}";
pub const ICON_EDIT: &str = "\u{F3DE}";
pub const ICON_ADD: &str = "\u{F10A}";
pub const ICON_SPEAKER: &str = "\u{F6FB}";
pub const ICON_HIDE: &str = "\u{E5F6}";
pub const ICON_UNDO: &str = "\u{F19A}";

pub const ICON_CHOICES: [(&str, &str); 10] = [
    ("play", "\u{F606}"),
    ("game", "\u{EEB9}"),
    ("chat", "\u{F287}"),
    ("music", "\u{E855}"),
    ("globe", "\u{F45B}"),
    ("code", "\u{F2F0}"),
    ("person", "\u{F5BE}"),
    ("mail", "\u{F507}"),
    ("camera", "\u{F255}"),
    ("speaker", "\u{F6FB}"),
];

pub fn icon_glyph(key: &str) -> Option<&'static str> {
    ICON_CHOICES
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, glyph)| *glyph)
}

pub fn icon(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(egui::FontId::new(
            size,
            egui::FontFamily::Name("icons".into()),
        ))
        .color(color)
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
    BrowseTarget,
    HideCapture(String),
    UnhideCaptureAll,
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
            icon: "play".into(),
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
    pub entries: &'a [Entry],
    pub error: Option<&'a str>,
    pub elevated: bool,
    pub edit_mode: bool,
    pub hotkey: &'a str,
    pub hidden_capture: usize,
}

fn short(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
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

fn launcher_tile(ui: &mut egui::Ui, entry: &Entry) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(62.0, 46.0), egui::Sense::click());
    let painter = ui.painter();
    let background = if response.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 7)
    };
    painter.rect_filled(rect, CornerRadius::same(10), background);

    let icon_center = rect.center_top() + Vec2::new(0.0, 15.0);
    match icon_glyph(&entry.icon) {
        Some(glyph) => painter.text(
            icon_center,
            Align2::CENTER_CENTER,
            glyph,
            FontId::new(16.0, FontFamily::Name("icons".into())),
            text(),
        ),
        None => painter.text(
            icon_center,
            Align2::CENTER_CENTER,
            short(&entry.icon, 2),
            FontId::proportional(14.0),
            text(),
        ),
    };
    painter.text(
        rect.center_bottom() - Vec2::new(0.0, 10.0),
        Align2::CENTER_CENTER,
        short(&entry.label, 9),
        FontId::proportional(9.5),
        dim(),
    );
    response.clicked()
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
                    egui::Button::new(icon(ICON_CLOSE, 13.0, dim()))
                        .frame(false)
                        .min_size(Vec2::new(18.0, 18.0)),
                )
                .clicked()
            {
                actions.push(Action::Close);
            }
        });
    });

    {
        let ui = &mut *ui;
            if let Some(message) = data.error {
                ui.add_space(2.0);
                ui.label(RichText::new(message).size(10.0).color(danger()));
            }

            section(ui, "오디오");
            for device in data.devices.iter() {
                if device_row(ui, &device.name, device.is_default) && !device.is_default {
                    actions.push(Action::SwitchDevice(Flow::Render, device.id.clone()));
                }
            }
            if !data.capture.is_empty() {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("녹음").size(9.5).color(dim()));
                    if data.hidden_capture > 0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(icon(ICON_UNDO, 11.0, dim()))
                                        .frame(false),
                                )
                                .on_hover_text(format!("숨긴 장치 {}개 복원", data.hidden_capture))
                                .clicked()
                            {
                                actions.push(Action::UnhideCaptureAll);
                            }
                        });
                    }
                });
                for device in data.capture.iter() {
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 20.0).max(80.0);
                        let selected = device.is_default;
                        let mut button = egui::Button::new(
                            RichText::new(short(&device.name, 34))
                                .size(11.5)
                                .color(if selected { accent() } else { text() }),
                        )
                        .min_size(Vec2::new(width, 21.0))
                        .frame(selected)
                        .corner_radius(CornerRadius::same(8));
                        if selected {
                            button = button.fill(selected_bg()).stroke(Stroke::NONE);
                        }
                        let clicked = ui.add(button).clicked();
                        let hide_clicked = ui
                            .add(egui::Button::new(icon(ICON_HIDE, 11.0, dim())).frame(false))
                            .on_hover_text("목록에서 숨기기")
                            .clicked();
                        if hide_clicked {
                            actions.push(Action::HideCapture(device.id.clone()));
                        } else if clicked && !selected && device.name != "숨겨진 장치" {
                            actions.push(Action::SwitchDevice(Flow::Capture, device.id.clone()));
                        }
                    });
                }
            }

            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(icon(ICON_SPEAKER, 12.0, dim()));
                ui.spacing_mut().slider_width = 195.0;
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
                let mut percent = (data.volume * 100.0).round() as i32;
                if ui
                    .add(
                        egui::DragValue::new(&mut percent)
                            .range(0..=100)
                            .speed(0.5)
                            .max_decimals(0)
                            .suffix("%"),
                    )
                    .changed()
                {
                    actions.push(Action::SetVolume(percent as f32 / 100.0));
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

            section(ui, "런처");
            ui.horizontal_wrapped(|ui| {
                for (index, entry) in data.entries.iter().enumerate() {
                    if launcher_tile(ui, entry) {
                        actions.push(Action::Launch(index));
                    }
                }
                if ui
                    .add(
                        egui::Button::new(icon(ICON_ADD, 16.0, dim()))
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
                            if ui
                                .add(
                                    egui::Button::new(icon(ICON_CLOSE, 11.0, dim()))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                actions.push(Action::DeleteEntry(index));
                            }
                            if ui
                                .add(
                                    egui::Button::new(icon(ICON_EDIT, 11.0, dim()))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                actions.push(Action::EditEntry(index));
                            }
                            if ui
                                .add(
                                    egui::Button::new(icon(ICON_DOWN, 11.0, dim()))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                actions.push(Action::MoveEntry(index, 1));
                            }
                            if ui
                                .add(
                                    egui::Button::new(icon(ICON_UP, 11.0, dim()))
                                        .frame(false),
                                )
                                .clicked()
                            {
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
                ui.label(RichText::new("아이콘").size(9.5).color(dim()));
                ui.horizontal_wrapped(|ui| {
                    for (key, glyph) in ICON_CHOICES {
                        let selected = draft.icon == key;
                        let mut button =
                            egui::Button::new(icon(glyph, 14.0, if selected { accent() } else { text() }))
                                .min_size(Vec2::splat(24.0))
                                .frame(selected)
                                .corner_radius(CornerRadius::same(6));
                        if selected {
                            button = button.fill(selected_bg());
                        }
                        if ui.add(button).clicked() {
                            draft.icon = key.to_string();
                        }
                    }
                });
                ui.label(RichText::new("대상").size(9.5).color(dim()));
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 70.0).max(90.0);
                    ui.add_sized(
                        [width, 22.0],
                        egui::TextEdit::singleline(&mut draft.target)
                            .hint_text("경로 또는 discord://"),
                    );
                    if ui
                        .button(RichText::new("찾아보기").size(9.5))
                        .clicked()
                    {
                        actions.push(Action::BrowseTarget);
                    }
                });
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
    }
}
