use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};

use crate::config::{BUTTON_SPECS, Config, RawConfig, StickConfig, parse_action};
use crate::engine::{EngineStatus, MapperEngine};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Buttons,
    Sticks,
    General,
    TomlPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoticeKind {
    Info,
    Success,
    Error,
}

struct Notice {
    kind: NoticeKind,
    text: String,
}

const QUICK_ACTIONS: &[(&str, &str)] = &[
    ("滑鼠左鍵 (mouse:left)", "mouse:left"),
    ("滑鼠右鍵 (mouse:right)", "mouse:right"),
    ("滑鼠中鍵 (mouse:middle)", "mouse:middle"),
    ("滾輪向上 (scroll:up)", "scroll:up"),
    ("滾輪向下 (scroll:down)", "scroll:down"),
    ("空白鍵 (key:space)", "key:space"),
    ("Enter (key:enter)", "key:enter"),
    ("Escape (key:esc)", "key:esc"),
    ("Shift (key:shift)", "key:shift"),
    ("Ctrl (key:ctrl)", "key:ctrl"),
    ("Tab (key:tab)", "key:tab"),
    ("Alt+Tab (combo:alt+tab)", "combo:alt+tab"),
    ("複製 (combo:ctrl+c)", "combo:ctrl+c"),
    ("貼上 (combo:ctrl+v)", "combo:ctrl+v"),
    ("清除綁定", ""),
];

pub fn run_gui(config_path: PathBuf, debug: bool) -> Result<(), String> {
    let (mut raw_config, startup_notice) = if config_path.exists() {
        match RawConfig::from_file(&config_path) {
            Ok(cfg) => (
                cfg,
                Some(Notice {
                    kind: NoticeKind::Info,
                    text: format!("已載入配置檔：{}", config_path.display()),
                }),
            ),
            Err(e) => (
                RawConfig::recommended(),
                Some(Notice {
                    kind: NoticeKind::Error,
                    text: format!("讀取配置失敗，已改用預設配置：{e}"),
                }),
            ),
        }
    } else {
        (
            RawConfig::recommended(),
            Some(Notice {
                kind: NoticeKind::Info,
                text: format!(
                    "找不到 {}，已載入預設配置（點擊「儲存並套用」即可建立檔案）",
                    config_path.display()
                ),
            }),
        )
    };

    if debug {
        raw_config.general.log_events = true;
    }

    let validated = Config::try_from_raw(raw_config.clone())
        .unwrap_or_else(|_| Config::try_from_raw(RawConfig::recommended()).expect("default valid"));

    let engine = MapperEngine::start(validated, true);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("petit")
            .with_inner_size([860.0, 660.0])
            .with_min_inner_size([680.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "petit",
        options,
        Box::new(move |cc| {
            configure_fonts_and_style(&cc.egui_ctx);
            Ok(Box::new(PetitApp {
                config_path_text: config_path.to_string_lossy().to_string(),
                raw: raw_config.clone(),
                saved_raw: raw_config,
                engine,
                tab: Tab::Buttons,
                notice: startup_notice,
            }))
        }),
    )
    .map_err(|e| format!("Failed to start petit GUI: {e}"))
}

fn configure_fonts_and_style(ctx: &egui::Context) {
    // Load a Windows CJK system font as fallback so Chinese labels render crisply.
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Windows\Fonts\msjh.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert(
                    "cjk_fallback".to_owned(),
                    egui::FontData::from_owned(bytes).into(),
                );
                if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    prop.push("cjk_fallback".to_owned());
                }
                if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    mono.push("cjk_fallback".to_owned());
                }
                ctx.set_fonts(fonts);
                break;
            }
        }
    }

    ctx.set_visuals(egui::Visuals::dark());
}

struct PetitApp {
    config_path_text: String,
    raw: RawConfig,
    saved_raw: RawConfig,
    engine: MapperEngine,
    tab: Tab,
    notice: Option<Notice>,
}

impl PetitApp {
    fn is_dirty(&self) -> bool {
        self.raw != self.saved_raw
    }

    fn apply_config(&mut self, also_save: bool) {
        let validated = match Config::try_from_raw(self.raw.clone()) {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: format!("配置驗證失敗：{e}"),
                });
                return;
            }
        };

        if also_save {
            let path = PathBuf::from(self.config_path_text.trim());
            if path.as_os_str().is_empty() {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: "請先輸入有效的配置檔路徑".to_string(),
                });
                return;
            }
            if let Err(e) = self.raw.save_to_file(&path) {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: format!("儲存失敗：{e}"),
                });
                return;
            }
            self.saved_raw = self.raw.clone();
            self.engine.reload_config(validated);
            self.notice = Some(Notice {
                kind: NoticeKind::Success,
                text: format!("已儲存至 {} 並即時套用", path.display()),
            });
        } else {
            self.engine.reload_config(validated);
            self.notice = Some(Notice {
                kind: NoticeKind::Success,
                text: "已即時套用配置（尚未寫入檔案）".to_string(),
            });
        }
    }

    fn reload_from_disk(&mut self) {
        let path = PathBuf::from(self.config_path_text.trim());
        match RawConfig::from_file(&path) {
            Ok(loaded) => match Config::try_from_raw(loaded.clone()) {
                Ok(validated) => {
                    self.raw = loaded.clone();
                    self.saved_raw = loaded;
                    self.engine.reload_config(validated);
                    self.notice = Some(Notice {
                        kind: NoticeKind::Success,
                        text: format!("已重新載入 {}", path.display()),
                    });
                }
                Err(e) => {
                    self.notice = Some(Notice {
                        kind: NoticeKind::Error,
                        text: format!("配置內容有誤：{e}"),
                    });
                }
            },
            Err(e) => {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: format!("載入失敗：{e}"),
                });
            }
        }
    }

    fn reset_default(&mut self) {
        self.raw = RawConfig::recommended();
        self.notice = Some(Notice {
            kind: NoticeKind::Info,
            text: "已重設為預設配置（點擊「套用」或「儲存並套用」生效）".to_string(),
        });
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("petit")
                    .size(22.0)
                    .strong()
                    .color(Color32::from_rgb(130, 195, 255)),
            );
            ui.label(
                RichText::new("手柄鍵鼠映射工具")
                    .size(13.0)
                    .color(Color32::from_gray(160)),
            );

            ui.separator();

            // Status pill
            let (dot_color, status_text) = if status.error.is_some() {
                (Color32::from_rgb(240, 90, 90), "引擎錯誤")
            } else if status.enabled {
                (Color32::from_rgb(80, 215, 130), "映射中")
            } else {
                (Color32::from_rgb(240, 190, 80), "已暫停")
            };
            ui.label(RichText::new(format!("● {status_text}")).color(dot_color).strong());

            let connected_count = status.gamepads.iter().filter(|g| g.connected).count();
            let gp_text = if connected_count > 0 {
                format!("{connected_count} 個手柄已連接")
            } else {
                "未偵測到手柄".to_string()
            };
            let gp_color = if connected_count > 0 {
                Color32::from_rgb(140, 220, 180)
            } else {
                Color32::from_gray(145)
            };
            ui.label(RichText::new(gp_text).color(gp_color));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let toggle_label = if status.enabled {
                    "⏸ 暫停映射"
                } else {
                    "▶ 開始映射"
                };
                if ui.button(RichText::new(toggle_label).strong()).clicked() {
                    self.engine.set_enabled(!status.enabled);
                }
            });
        });

        ui.add_space(6.0);

        // Config file bar
        ui.horizontal(|ui| {
            ui.label("配置檔：");
            ui.add(
                egui::TextEdit::singleline(&mut self.config_path_text)
                    .desired_width(240.0)
                    .hint_text("config.toml"),
            );
            if ui.button("載入").clicked() {
                self.reload_from_disk();
            }
            if ui.button("套用").clicked() {
                self.apply_config(false);
            }
            if ui
                .button(RichText::new("儲存並套用").strong())
                .clicked()
            {
                self.apply_config(true);
            }
            if ui.button("重設預設").clicked() {
                self.reset_default();
            }
            if self.is_dirty() {
                ui.label(
                    RichText::new("● 未儲存")
                        .color(Color32::from_rgb(245, 190, 90))
                        .small(),
                );
            }
        });

        // Engine error or notice banner
        if let Some(err) = &status.error {
            ui.add_space(4.0);
            ui.colored_label(Color32::from_rgb(245, 105, 105), format!("⚠ {err}"));
        } else if let Some(notice) = &self.notice {
            ui.add_space(4.0);
            let color = match notice.kind {
                NoticeKind::Info => Color32::from_rgb(150, 195, 240),
                NoticeKind::Success => Color32::from_rgb(100, 220, 145),
                NoticeKind::Error => Color32::from_rgb(245, 105, 105),
            };
            ui.colored_label(color, &notice.text);
        }

        ui.add_space(6.0);
        ui.separator();

        // Navigation tabs
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Buttons, "按鍵映射");
            ui.selectable_value(&mut self.tab, Tab::Sticks, "搖桿設定");
            ui.selectable_value(&mut self.tab, Tab::General, "一般與板機");
            ui.selectable_value(&mut self.tab, Tab::TomlPreview, "TOML 預覽");
        });
        ui.add_space(2.0);
    }

    fn render_buttons_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        ui.label(
            RichText::new(
                "格式：key:space（單鍵）、combo:alt+tab（組合鍵）、mouse:left（滑鼠）、scroll:up（滾輪）、text:hello（文字），留空表示未綁定。",
            )
            .small()
            .color(Color32::from_gray(165)),
        );
        ui.add_space(8.0);

        let groups = [
            ("Face", "面鍵 (Face Buttons)"),
            ("Triggers", "肩鍵與板機 (Shoulders & Triggers)"),
            ("D-Pad", "方向鍵 (D-Pad)"),
            ("Menu & Sticks", "選單與搖桿按壓 (Menu & Sticks)"),
        ];

        egui::ScrollArea::vertical().show(ui, |ui| {
            for (group_id, group_title) in groups {
                ui.add_space(4.0);
                ui.label(RichText::new(group_title).strong().size(14.0));
                ui.add_space(4.0);

                egui::Grid::new(format!("btn_grid_{group_id}"))
                    .num_columns(4)
                    .spacing([10.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for &(key, label, group) in BUTTON_SPECS {
                            if group != group_id {
                                continue;
                            }
                            let is_pressed = status.pressed_buttons.iter().any(|b| b == key);
                            let indicator_color = if is_pressed {
                                Color32::from_rgb(90, 225, 255)
                            } else {
                                Color32::from_gray(80)
                            };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(indicator_color));
                                ui.label(label);
                            });

                            let mut val = self.raw.buttons.get(key).cloned().unwrap_or_default();
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut val)
                                    .desired_width(210.0)
                                    .hint_text("未綁定"),
                            );
                            if resp.changed() {
                                if val.trim().is_empty() {
                                    self.raw.buttons.remove(key);
                                } else {
                                    self.raw.buttons.insert(key.to_string(), val.clone());
                                }
                            }

                            // Quick preset menu
                            ui.menu_button("常用 ▾", |ui| {
                                for &(preset_label, preset_val) in QUICK_ACTIONS {
                                    if ui.button(preset_label).clicked() {
                                        if preset_val.is_empty() {
                                            self.raw.buttons.remove(key);
                                        } else {
                                            self.raw
                                                .buttons
                                                .insert(key.to_string(), preset_val.to_string());
                                        }
                                        ui.close();
                                    }
                                }
                            });

                            // Live validation indicator
                            let current = self.raw.buttons.get(key).map(String::as_str).unwrap_or("");
                            if current.trim().is_empty() {
                                ui.label(RichText::new("—").color(Color32::from_gray(110)));
                            } else {
                                match parse_action(current) {
                                    Ok(_) => {
                                        ui.label(
                                            RichText::new("✓")
                                                .color(Color32::from_rgb(90, 215, 130)),
                                        );
                                    }
                                    Err(err) => {
                                        ui.label(
                                            RichText::new("✗")
                                                .color(Color32::from_rgb(245, 100, 100)),
                                        )
                                        .on_hover_text(err);
                                    }
                                }
                            }

                            ui.end_row();
                        }
                    });
                ui.add_space(10.0);
            }
        });
    }

    fn render_sticks_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let default_dz = self.raw.general.deadzone;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.columns(2, |cols| {
                render_stick_editor(
                    &mut cols[0],
                    "left_stick",
                    "左搖桿 (Left Stick)",
                    &mut self.raw.left_stick,
                    default_dz,
                    status.left_stick,
                );
                render_stick_editor(
                    &mut cols[1],
                    "right_stick",
                    "右搖桿 (Right Stick)",
                    &mut self.raw.right_stick,
                    default_dz,
                    status.right_stick,
                );
            });
        });
    }

    fn render_general_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("general_settings_grid")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label("輪詢頻率 (Poll Rate Hz)：");
                    ui.add(
                        egui::Slider::new(&mut self.raw.general.poll_rate_hz, 30..=500)
                            .suffix(" Hz"),
                    );
                    ui.end_row();

                    ui.label("全域預設死區 (Deadzone)：");
                    ui.add(
                        egui::Slider::new(&mut self.raw.general.deadzone, 0.0..=0.5)
                            .fixed_decimals(2),
                    );
                    ui.end_row();

                    ui.label("類比板機觸發閾值 (Trigger)：");
                    ui.add(
                        egui::Slider::new(&mut self.raw.triggers.threshold, 0.05..=0.95)
                            .fixed_decimals(2),
                    );
                    ui.end_row();

                    ui.label("目標手柄：");
                    let selected_label = match self.raw.general.gamepad_index {
                        None => "所有已連接的手柄".to_string(),
                        Some(idx) => {
                            if let Some(gp) = status.gamepads.iter().find(|g| g.index == idx) {
                                format!("[#{idx}] {}", gp.name)
                            } else {
                                format!("[#{idx}]")
                            }
                        }
                    };
                    egui::ComboBox::from_id_salt("target_gamepad_combo")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.raw.general.gamepad_index,
                                None,
                                "所有已連接的手柄",
                            );
                            for gp in &status.gamepads {
                                ui.selectable_value(
                                    &mut self.raw.general.gamepad_index,
                                    Some(gp.index),
                                    format!("[#{}] {}", gp.index, gp.name),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("終端事件除錯輸出：");
                    ui.checkbox(&mut self.raw.general.log_events, "啟用 log_events");
                    ui.end_row();
                });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(RichText::new("已偵測的手柄").strong().size(14.0));
            ui.add_space(4.0);
            if status.gamepads.is_empty() {
                ui.label(
                    RichText::new("尚未偵測到手柄，請插入或開啟控制器。")
                        .color(Color32::from_gray(150)),
                );
            } else {
                for gp in &status.gamepads {
                    let badge = if gp.connected { "已連接" } else { "已斷線" };
                    let color = if gp.connected {
                        Color32::from_rgb(100, 220, 145)
                    } else {
                        Color32::from_gray(140)
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("[#{}]", gp.index)).monospace());
                        ui.label(&gp.name);
                        ui.label(RichText::new(format!("({badge})")).color(color).small());
                    });
                }
            }

            ui.add_space(14.0);
            ui.label(RichText::new("即時事件監控").strong().size(14.0));
            ui.add_space(4.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_height(130.0);
                ui.set_width(ui.available_width());
                if status.recent_events.is_empty() {
                    ui.label(
                        RichText::new("尚無事件記錄（按下手柄按鍵或移動搖桿即可在此看到事件）")
                            .color(Color32::from_gray(140))
                            .small(),
                    );
                } else {
                    for line in status.recent_events.iter().rev().take(12) {
                        ui.label(RichText::new(line).monospace().small());
                    }
                }
            });
        });
    }

    fn render_toml_preview_tab(&mut self, ui: &mut egui::Ui) {
        let preview = match self.raw.to_toml_string() {
            Ok(s) => s,
            Err(e) => format!("# 序列化錯誤：{e}"),
        };

        ui.horizontal(|ui| {
            ui.label("即時產生的 TOML 配置預覽：");
            if ui.button("複製 TOML").clicked() {
                ui.ctx().copy_text(preview.clone());
                self.notice = Some(Notice {
                    kind: NoticeKind::Success,
                    text: "已複製 TOML 到剪貼簿".to_string(),
                });
            }
        });
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut text = preview;
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(26)
                    .interactive(false),
            );
        });
    }
}

impl eframe::App for PetitApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let status = self.engine.snapshot();

        egui::Panel::top("petit_top_panel").show(ui, |ui| {
            self.render_top_bar(ui, &status);
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Buttons => self.render_buttons_tab(ui, &status),
            Tab::Sticks => self.render_sticks_tab(ui, &status),
            Tab::General => self.render_general_tab(ui, &status),
            Tab::TomlPreview => self.render_toml_preview_tab(ui),
        });

        // Keep UI live for stick visualizers and button press indicators
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }

    fn on_exit(&mut self) {
        self.engine.shutdown();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StickModeChoice {
    None,
    Keys,
    Mouse,
    Scroll,
}

impl StickModeChoice {
    fn from_config(cfg: &StickConfig) -> Self {
        match cfg {
            StickConfig::None => Self::None,
            StickConfig::Keys { .. } => Self::Keys,
            StickConfig::Mouse { .. } => Self::Mouse,
            StickConfig::Scroll { .. } => Self::Scroll,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::None => "停用 (None)",
            Self::Keys => "鍵盤方向 (Keys)",
            Self::Mouse => "滑鼠移動 (Mouse)",
            Self::Scroll => "滑鼠滾輪 (Scroll)",
        }
    }
}

fn render_stick_editor(
    ui: &mut egui::Ui,
    id_prefix: &str,
    title: &str,
    stick: &mut StickConfig,
    default_dz: f32,
    live_pos: (f32, f32),
) {
    egui::Frame::group(ui.style())
        .inner_margin(12.0)
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(15.0));
            ui.add_space(6.0);

            let effective_dz = match stick {
                StickConfig::None => default_dz,
                StickConfig::Keys { deadzone, .. }
                | StickConfig::Mouse { deadzone, .. }
                | StickConfig::Scroll { deadzone, .. } => deadzone.unwrap_or(default_dz),
            };

            // Live stick visualizer
            ui.horizontal(|ui| {
                draw_stick_visualizer(ui, live_pos, effective_dz);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("X: {:+.2}", live_pos.0))
                            .monospace()
                            .small(),
                    );
                    ui.label(
                        RichText::new(format!("Y: {:+.2}", live_pos.1))
                            .monospace()
                            .small(),
                    );
                    ui.add_space(4.0);
                    ui.label("模式：");
                    let mut mode = StickModeChoice::from_config(stick);
                    let prev_mode = mode;
                    egui::ComboBox::from_id_salt(format!("{id_prefix}_mode"))
                        .selected_text(mode.label())
                        .show_ui(ui, |ui| {
                            for choice in [
                                StickModeChoice::Keys,
                                StickModeChoice::Mouse,
                                StickModeChoice::Scroll,
                                StickModeChoice::None,
                            ] {
                                ui.selectable_value(&mut mode, choice, choice.label());
                            }
                        });
                    if mode != prev_mode {
                        *stick = match mode {
                            StickModeChoice::None => StickConfig::None,
                            StickModeChoice::Keys => StickConfig::Keys {
                                deadzone: Some(0.20),
                                up: Some("key:w".to_string()),
                                down: Some("key:s".to_string()),
                                left: Some("key:a".to_string()),
                                right: Some("key:d".to_string()),
                            },
                            StickModeChoice::Mouse => StickConfig::Mouse {
                                deadzone: Some(0.12),
                                sensitivity: 900.0,
                                curve: 1.6,
                                invert_x: false,
                                invert_y: false,
                            },
                            StickModeChoice::Scroll => StickConfig::Scroll {
                                deadzone: Some(0.20),
                                speed: 14.0,
                                invert_x: false,
                                invert_y: false,
                            },
                        };
                    }
                });
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            match stick {
                StickConfig::None => {
                    ui.label(
                        RichText::new("此搖桿目前已停用。").color(Color32::from_gray(150)),
                    );
                }
                StickConfig::Keys {
                    deadzone,
                    up,
                    down,
                    left,
                    right,
                } => {
                    render_optional_deadzone(ui, deadzone, default_dz);
                    ui.add_space(4.0);
                    egui::Grid::new(format!("{id_prefix}_keys_grid"))
                        .num_columns(3)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            render_direction_input(ui, "上 (Up)：", up);
                            render_direction_input(ui, "下 (Down)：", down);
                            render_direction_input(ui, "左 (Left)：", left);
                            render_direction_input(ui, "右 (Right)：", right);
                        });
                }
                StickConfig::Mouse {
                    deadzone,
                    sensitivity,
                    curve,
                    invert_x,
                    invert_y,
                } => {
                    render_optional_deadzone(ui, deadzone, default_dz);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("靈敏度：");
                        ui.add(
                            egui::Slider::new(sensitivity, 100.0..=3000.0)
                                .suffix(" px/s")
                                .fixed_decimals(0),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("響應曲線：");
                        ui.add(egui::Slider::new(curve, 1.0..=3.0).fixed_decimals(2));
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(invert_x, "反轉 X 軸");
                        ui.checkbox(invert_y, "反轉 Y 軸");
                    });
                }
                StickConfig::Scroll {
                    deadzone,
                    speed,
                    invert_x,
                    invert_y,
                } => {
                    render_optional_deadzone(ui, deadzone, default_dz);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("滾動速度：");
                        ui.add(
                            egui::Slider::new(speed, 1.0..=60.0)
                                .suffix(" /s")
                                .fixed_decimals(1),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(invert_x, "反轉水平");
                        ui.checkbox(invert_y, "反轉垂直");
                    });
                }
            }
        });
}

fn render_optional_deadzone(ui: &mut egui::Ui, deadzone: &mut Option<f32>, default_dz: f32) {
    let mut custom = deadzone.is_some();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut custom, "自訂死區").changed() {
            if custom {
                *deadzone = Some(default_dz);
            } else {
                *deadzone = None;
            }
        }
        if let Some(dz) = deadzone.as_mut() {
            ui.add(egui::Slider::new(dz, 0.0..=0.5).fixed_decimals(2));
        } else {
            ui.label(
                RichText::new(format!("使用全域預設 ({default_dz:.2})"))
                    .small()
                    .color(Color32::from_gray(150)),
            );
        }
    });
}

fn render_direction_input(ui: &mut egui::Ui, label: &str, slot: &mut Option<String>) {
    ui.label(label);
    let mut text = slot.clone().unwrap_or_default();
    if ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(140.0)
                .hint_text("未綁定"),
        )
        .changed()
    {
        if text.trim().is_empty() {
            *slot = None;
        } else {
            *slot = Some(text.clone());
        }
    }
    if text.trim().is_empty() {
        ui.label(RichText::new("—").color(Color32::from_gray(110)));
    } else {
        match parse_action(&text) {
            Ok(_) => {
                ui.label(RichText::new("✓").color(Color32::from_rgb(90, 215, 130)));
            }
            Err(err) => {
                ui.label(RichText::new("✗").color(Color32::from_rgb(245, 100, 100)))
                    .on_hover_text(err);
            }
        }
    }
    ui.end_row();
}

fn draw_stick_visualizer(ui: &mut egui::Ui, pos: (f32, f32), deadzone: f32) {
    let size = Vec2::splat(96.0);
    let (rect, _resp) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);

    let center = rect.center();
    let radius = rect.width() * 0.44;

    // Outer background & ring
    painter.circle_filled(center, radius, Color32::from_gray(28));
    painter.circle_stroke(center, radius, Stroke::new(1.5, Color32::from_gray(95)));

    // Crosshair
    painter.line_segment(
        [
            Pos2::new(center.x - radius, center.y),
            Pos2::new(center.x + radius, center.y),
        ],
        Stroke::new(1.0, Color32::from_gray(50)),
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - radius),
            Pos2::new(center.x, center.y + radius),
        ],
        Stroke::new(1.0, Color32::from_gray(50)),
    );

    // Deadzone ring
    let dz_r = radius * deadzone.clamp(0.0, 0.99);
    painter.circle_stroke(
        center,
        dz_r,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(245, 190, 90, 140)),
    );

    // Live stick dot (invert Y for screen coordinates)
    let mag = (pos.0 * pos.0 + pos.1 * pos.1).sqrt();
    let clamped_x = pos.0.clamp(-1.0, 1.0);
    let clamped_y = pos.1.clamp(-1.0, 1.0);
    let dot = Pos2::new(center.x + clamped_x * radius, center.y - clamped_y * radius);
    let dot_color = if mag > deadzone {
        Color32::from_rgb(90, 225, 255)
    } else {
        Color32::from_gray(165)
    };
    painter.circle_filled(dot, 5.0, dot_color);
}
