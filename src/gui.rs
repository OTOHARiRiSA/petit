use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Color32, CornerRadius, Event, Key, Modifiers, PointerButton, Pos2, RichText, Sense,
    Stroke, Vec2,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StickDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CaptureTarget {
    Button(String),
    StickDir { left: bool, dir: StickDir },
}

struct CaptureState {
    target: CaptureTarget,
    just_started: bool,
    seen_modifiers: Modifiers,
    was_engine_enabled: bool,
}

const QUICK_ACTIONS: &[(&str, &str)] = &[
    ("滑鼠左鍵 (mouse:left)", "mouse:left"),
    ("滑鼠右鍵 (mouse:right)", "mouse:right"),
    ("滑鼠中鍵 (mouse:middle)", "mouse:middle"),
    ("滑鼠側鍵返回 (mouse:back)", "mouse:back"),
    ("滑鼠側鍵前進 (mouse:forward)", "mouse:forward"),
    ("滾輪向上 (scroll:up)", "scroll:up"),
    ("滾輪向下 (scroll:down)", "scroll:down"),
    ("橫向滾輪左 (scroll:left)", "scroll:left"),
    ("橫向滾輪右 (scroll:right)", "scroll:right"),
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
            .with_inner_size([880.0, 680.0])
            .with_min_inner_size([640.0, 480.0]),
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
                capture: None,
                manual_edit: None,
                cancel_capture_rect: None,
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
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        // Dedicated, comfortable right-side scrollbar that adapts cleanly to window size
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 10.0;
        style.spacing.scroll.bar_inner_margin = 4.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
    });
}

struct PetitApp {
    config_path_text: String,
    raw: RawConfig,
    saved_raw: RawConfig,
    engine: MapperEngine,
    tab: Tab,
    notice: Option<Notice>,
    capture: Option<CaptureState>,
    manual_edit: Option<CaptureTarget>,
    cancel_capture_rect: Option<egui::Rect>,
}

impl PetitApp {
    fn is_dirty(&self) -> bool {
        self.raw != self.saved_raw
    }

    fn start_capture(&mut self, target: CaptureTarget, currently_enabled: bool) {
        let was_enabled = self
            .capture
            .as_ref()
            .map(|c| c.was_engine_enabled)
            .unwrap_or(currently_enabled);
        if currently_enabled {
            self.engine.set_enabled(false);
        }
        self.manual_edit = None;
        self.capture = Some(CaptureState {
            target,
            just_started: true,
            seen_modifiers: Modifiers::NONE,
            was_engine_enabled: was_enabled,
        });
    }

    fn finish_capture(&mut self, captured_action: Option<String>) {
        if let Some(state) = self.capture.take() {
            if let Some(action) = captured_action {
                self.set_target_action(&state.target, action.clone());
                self.notice = Some(Notice {
                    kind: NoticeKind::Info,
                    text: format!("已錄製：{action}（點擊「套用」或「儲存並套用」生效）"),
                });
            }
            if state.was_engine_enabled {
                self.engine.set_enabled(true);
            }
        }
    }

    fn set_target_action(&mut self, target: &CaptureTarget, action: String) {
        match target {
            CaptureTarget::Button(key) => {
                if action.trim().is_empty() {
                    self.raw.buttons.remove(key);
                } else {
                    self.raw.buttons.insert(key.clone(), action);
                }
            }
            CaptureTarget::StickDir { left, dir } => {
                let stick = if *left {
                    &mut self.raw.left_stick
                } else {
                    &mut self.raw.right_stick
                };
                if let StickConfig::Keys {
                    up,
                    down,
                    left: l,
                    right: r,
                    ..
                } = stick
                {
                    let slot = match dir {
                        StickDir::Up => up,
                        StickDir::Down => down,
                        StickDir::Left => l,
                        StickDir::Right => r,
                    };
                    if action.trim().is_empty() {
                        *slot = None;
                    } else {
                        *slot = Some(action);
                    }
                }
            }
        }
    }

    fn process_shortcut_capture(&mut self, ctx: &egui::Context) {
        let Some(ref mut state) = self.capture else {
            return;
        };

        if state.just_started {
            state.just_started = false;
            return;
        }

        let cancel_rect = self.cancel_capture_rect;
        let mut result: Option<Option<String>> = None;

        ctx.input(|i| {
            // 1. Check keyboard key press events
            for ev in &i.events {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    if *key == Key::Escape && !modifiers.any() {
                        result = Some(None); // cancel
                        return;
                    }
                    if let Some(action) = format_key_with_modifiers(*key, *modifiers) {
                        result = Some(Some(action));
                        return;
                    }
                }
            }

            // 2. Check standalone modifier press & release (e.g. user pressed Shift alone)
            let cur_mods = i.modifiers;
            if cur_mods.any() {
                state.seen_modifiers = state.seen_modifiers | cur_mods;
            } else if state.seen_modifiers.any() {
                if let Some(action) = format_standalone_modifier(state.seen_modifiers) {
                    result = Some(Some(action));
                    return;
                }
                state.seen_modifiers = Modifiers::NONE;
            }

            // 3. Check mouse button press (ignore if clicking the "取消" button)
            let pointer_pos = i.pointer.interact_pos();
            let on_cancel = match (pointer_pos, cancel_rect) {
                (Some(p), Some(r)) => r.contains(p),
                _ => false,
            };
            if !on_cancel {
                for (btn, name) in [
                    (PointerButton::Primary, "mouse:left"),
                    (PointerButton::Secondary, "mouse:right"),
                    (PointerButton::Middle, "mouse:middle"),
                    (PointerButton::Extra1, "mouse:back"),
                    (PointerButton::Extra2, "mouse:forward"),
                ] {
                    if i.pointer.button_pressed(btn) {
                        result = Some(Some(name.to_string()));
                        return;
                    }
                }
            }

            // 4. Check scroll wheel (vertical & horizontal / side wheel)
            let scroll = i.smooth_scroll_delta;
            if scroll.y.abs() >= scroll.x.abs() && scroll.y.abs() > 0.5 {
                let dir = if scroll.y > 0.0 {
                    "scroll:up"
                } else {
                    "scroll:down"
                };
                result = Some(Some(dir.to_string()));
            } else if scroll.x.abs() > 0.5 {
                let dir = if scroll.x < 0.0 {
                    "scroll:left"
                } else {
                    "scroll:right"
                };
                result = Some(Some(dir.to_string()));
            }
        });

        if let Some(captured) = result {
            self.finish_capture(captured);
        }
    }

    fn apply_config(&mut self, also_save: bool) {
        self.finish_capture(None);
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
        self.finish_capture(None);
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
        self.finish_capture(None);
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
            } else if self.capture.is_some() {
                (Color32::from_rgb(90, 200, 255), "錄製按鍵中...")
            } else if status.enabled {
                (Color32::from_rgb(80, 215, 130), "映射中")
            } else {
                (Color32::from_rgb(240, 190, 80), "已暫停")
            };
            ui.label(
                RichText::new(format!("● {status_text}"))
                    .color(dot_color)
                    .strong(),
            );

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
                    self.finish_capture(None);
                    self.engine.set_enabled(!status.enabled);
                }
            });
        });

        ui.add_space(6.0);

        // Config file bar
        ui.horizontal_wrapped(|ui| {
            ui.label("配置檔：");
            ui.add_sized(
                [260.0, 22.0],
                egui::TextEdit::singleline(&mut self.config_path_text).hint_text("config.toml"),
            );
            if ui.button("載入").clicked() {
                self.reload_from_disk();
            }
            if ui.button("套用").clicked() {
                self.apply_config(false);
            }
            if ui.button(RichText::new("儲存並套用").strong()).clicked() {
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
            if ui
                .selectable_value(&mut self.tab, Tab::Buttons, "按鍵映射")
                .clicked()
            {
                self.finish_capture(None);
            }
            if ui
                .selectable_value(&mut self.tab, Tab::Sticks, "搖桿設定")
                .clicked()
            {
                self.finish_capture(None);
            }
            if ui
                .selectable_value(&mut self.tab, Tab::General, "一般與板機")
                .clicked()
            {
                self.finish_capture(None);
            }
            if ui
                .selectable_value(&mut self.tab, Tab::TomlPreview, "TOML 預覽")
                .clicked()
            {
                self.finish_capture(None);
            }
        });
        ui.add_space(2.0);
    }

    fn render_buttons_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        ui.label(
            RichText::new(
                "點擊按鍵框後，直接按下鍵盤（含組合鍵）、滑鼠按鍵或滾輪即可快速設定；也可點擊 ✎ 手動輸入或從「常用 ▾」選擇。",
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

        let is_capturing_any = self.capture.is_some();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, !is_capturing_any);

                for (group_id, group_title) in groups {
                    ui.add_space(4.0);
                    ui.label(RichText::new(group_title).strong().size(14.0));
                    ui.add_space(4.0);

                    egui::Grid::new(format!("btn_grid_{group_id}"))
                        .num_columns(5)
                        .spacing([8.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            for &(key, label, group) in BUTTON_SPECS {
                                if group != group_id {
                                    continue;
                                }
                                let target = CaptureTarget::Button(key.to_string());
                                let is_pressed =
                                    status.pressed_buttons.iter().any(|b| b == key);
                                let indicator_color = if is_pressed {
                                    Color32::from_rgb(90, 225, 255)
                                } else {
                                    Color32::from_gray(80)
                                };
                                ui.horizontal(|ui| {
                                    ui.set_min_width(195.0);
                                    ui.label(RichText::new("●").color(indicator_color));
                                    ui.label(label);
                                });

                                let current_val =
                                    self.raw.buttons.get(key).cloned().unwrap_or_default();

                                let is_this_capturing = self
                                    .capture
                                    .as_ref()
                                    .is_some_and(|c| c.target == target);
                                let is_this_manual = self.manual_edit.as_ref() == Some(&target);

                                if is_this_capturing {
                                    let btn = egui::Button::new(
                                        RichText::new("請按下按鍵 / 滑鼠 / 滾輪...")
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(Color32::from_rgb(35, 95, 165))
                                    .stroke(Stroke::new(1.5, Color32::from_rgb(110, 195, 255)));
                                    ui.add_sized([240.0, 24.0], btn);
                                } else if is_this_manual {
                                    let mut val = current_val.clone();
                                    let resp = ui.add_sized(
                                        [240.0, 24.0],
                                        egui::TextEdit::singleline(&mut val)
                                            .hint_text("輸入動作，例如 key:space"),
                                    );
                                    if resp.changed() {
                                        self.set_target_action(&target, val);
                                    }
                                    if resp.lost_focus() {
                                        self.manual_edit = None;
                                    }
                                } else {
                                    let display_text = if current_val.is_empty() {
                                        RichText::new("點擊按下按鍵設定...")
                                            .color(Color32::from_gray(120))
                                    } else {
                                        RichText::new(&current_val)
                                            .monospace()
                                            .color(Color32::from_gray(235))
                                    };
                                    let btn = egui::Button::new(display_text)
                                        .fill(Color32::from_gray(32))
                                        .stroke(Stroke::new(1.0, Color32::from_gray(68)));
                                    if ui
                                        .add_sized([240.0, 24.0], btn)
                                        .on_hover_text("點擊後直接按鍵盤、滑鼠或滾輪進行綁定")
                                        .clicked()
                                    {
                                        self.start_capture(target.clone(), status.enabled);
                                    }
                                }

                                // Manual edit or Cancel button
                                if is_this_capturing {
                                    let cancel_resp = ui.button("取消");
                                    self.cancel_capture_rect = Some(cancel_resp.rect);
                                    if cancel_resp.clicked() {
                                        self.finish_capture(None);
                                    }
                                } else if ui
                                    .button(if is_this_manual { "完成" } else { "✎" })
                                    .on_hover_text("手動輸入文字")
                                    .clicked()
                                {
                                    if is_this_manual {
                                        self.manual_edit = None;
                                    } else {
                                        self.finish_capture(None);
                                        self.manual_edit = Some(target.clone());
                                    }
                                }

                                // Quick preset menu
                                ui.menu_button("常用 ▾", |ui| {
                                    for &(preset_label, preset_val) in QUICK_ACTIONS {
                                        if ui.button(preset_label).clicked() {
                                            self.finish_capture(None);
                                            self.manual_edit = None;
                                            self.set_target_action(
                                                &target,
                                                preset_val.to_string(),
                                            );
                                            ui.close();
                                        }
                                    }
                                });

                                // Live validation indicator
                                let current = self
                                    .raw
                                    .buttons
                                    .get(key)
                                    .map(String::as_str)
                                    .unwrap_or("");
                                render_validation_badge(ui, current);

                                ui.end_row();
                            }
                        });
                    ui.add_space(10.0);
                }
            });
    }

    fn render_sticks_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let default_dz = self.raw.general.deadzone;
        let is_capturing_any = self.capture.is_some();
        let wide = ui.available_width() >= 680.0;

        let mut pending_start_capture: Option<CaptureTarget> = None;
        let mut pending_cancel_capture = false;
        let mut pending_manual_toggle: Option<CaptureTarget> = None;
        let mut cancel_rect = self.cancel_capture_rect;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, !is_capturing_any);

                if wide {
                    ui.columns(2, |cols| {
                        render_stick_editor(
                            &mut cols[0],
                            "left_stick",
                            true,
                            "左搖桿 (Left Stick)",
                            &mut self.raw.left_stick,
                            default_dz,
                            status.left_stick,
                            self.capture.as_ref().map(|c| &c.target),
                            self.manual_edit.as_ref(),
                            &mut pending_start_capture,
                            &mut pending_cancel_capture,
                            &mut pending_manual_toggle,
                            &mut cancel_rect,
                        );
                        render_stick_editor(
                            &mut cols[1],
                            "right_stick",
                            false,
                            "右搖桿 (Right Stick)",
                            &mut self.raw.right_stick,
                            default_dz,
                            status.right_stick,
                            self.capture.as_ref().map(|c| &c.target),
                            self.manual_edit.as_ref(),
                            &mut pending_start_capture,
                            &mut pending_cancel_capture,
                            &mut pending_manual_toggle,
                            &mut cancel_rect,
                        );
                    });
                } else {
                    render_stick_editor(
                        ui,
                        "left_stick",
                        true,
                        "左搖桿 (Left Stick)",
                        &mut self.raw.left_stick,
                        default_dz,
                        status.left_stick,
                        self.capture.as_ref().map(|c| &c.target),
                        self.manual_edit.as_ref(),
                        &mut pending_start_capture,
                        &mut pending_cancel_capture,
                        &mut pending_manual_toggle,
                        &mut cancel_rect,
                    );
                    ui.add_space(10.0);
                    render_stick_editor(
                        ui,
                        "right_stick",
                        false,
                        "右搖桿 (Right Stick)",
                        &mut self.raw.right_stick,
                        default_dz,
                        status.right_stick,
                        self.capture.as_ref().map(|c| &c.target),
                        self.manual_edit.as_ref(),
                        &mut pending_start_capture,
                        &mut pending_cancel_capture,
                        &mut pending_manual_toggle,
                        &mut cancel_rect,
                    );
                }
            });

        self.cancel_capture_rect = cancel_rect;
        if pending_cancel_capture {
            self.finish_capture(None);
        }
        if let Some(target) = pending_start_capture {
            self.start_capture(target, status.enabled);
        }
        if let Some(target) = pending_manual_toggle {
            if self.manual_edit.as_ref() == Some(&target) {
                self.manual_edit = None;
            } else {
                self.finish_capture(None);
                self.manual_edit = Some(target);
            }
        }
    }

    fn render_general_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let is_capturing_any = self.capture.is_some();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, !is_capturing_any);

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
                            RichText::new(
                                "尚無事件記錄（按下手柄按鍵或移動搖桿即可在此看到事件）",
                            )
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

        let is_capturing_any = self.capture.is_some();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, !is_capturing_any);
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
        // Process active shortcut capture before rendering widgets
        self.process_shortcut_capture(ui.ctx());
        self.cancel_capture_rect = None;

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

/// Forwards horizontal/side thumb-wheel scrolling (`delta.x`) into vertical scroll
/// so mice with side scroll wheels can scroll GUI panels effortlessly.
fn forward_side_wheel_to_vertical(ui: &mut egui::Ui, enabled: bool) {
    if !enabled {
        return;
    }
    let side_delta = ui.input(|i| {
        if i.smooth_scroll_delta.y.abs() < 0.01 && i.smooth_scroll_delta.x.abs() > 0.01 {
            i.smooth_scroll_delta.x
        } else {
            0.0
        }
    });
    if side_delta != 0.0 {
        ui.scroll_with_delta(Vec2::new(0.0, side_delta));
    }
}

fn render_validation_badge(ui: &mut egui::Ui, current: &str) {
    if current.trim().is_empty() {
        ui.label(RichText::new("—").color(Color32::from_gray(110)));
    } else {
        match parse_action(current) {
            Ok(_) => {
                ui.label(RichText::new("✓").color(Color32::from_rgb(90, 215, 130)));
            }
            Err(err) => {
                ui.label(RichText::new("✗").color(Color32::from_rgb(245, 100, 100)))
                    .on_hover_text(err);
            }
        }
    }
}

fn format_standalone_modifier(mods: Modifiers) -> Option<String> {
    if mods.ctrl {
        Some("key:ctrl".to_string())
    } else if mods.shift {
        Some("key:shift".to_string())
    } else if mods.alt {
        Some("key:alt".to_string())
    } else if mods.mac_cmd {
        Some("key:meta".to_string())
    } else {
        None
    }
}

fn format_key_with_modifiers(key: Key, mods: Modifiers) -> Option<String> {
    let key_str = egui_key_to_config_name(key)?;
    let mut parts: Vec<&str> = Vec::new();
    if mods.ctrl {
        parts.push("ctrl");
    }
    if mods.alt {
        parts.push("alt");
    }
    if mods.shift {
        parts.push("shift");
    }
    if mods.mac_cmd {
        parts.push("meta");
    }
    if parts.is_empty() {
        Some(format!("key:{key_str}"))
    } else {
        parts.push(key_str);
        Some(format!("combo:{}", parts.join("+")))
    }
}

fn egui_key_to_config_name(key: Key) -> Option<&'static str> {
    match key {
        Key::A => Some("a"),
        Key::B => Some("b"),
        Key::C => Some("c"),
        Key::D => Some("d"),
        Key::E => Some("e"),
        Key::F => Some("f"),
        Key::G => Some("g"),
        Key::H => Some("h"),
        Key::I => Some("i"),
        Key::J => Some("j"),
        Key::K => Some("k"),
        Key::L => Some("l"),
        Key::M => Some("m"),
        Key::N => Some("n"),
        Key::O => Some("o"),
        Key::P => Some("p"),
        Key::Q => Some("q"),
        Key::R => Some("r"),
        Key::S => Some("s"),
        Key::T => Some("t"),
        Key::U => Some("u"),
        Key::V => Some("v"),
        Key::W => Some("w"),
        Key::X => Some("x"),
        Key::Y => Some("y"),
        Key::Z => Some("z"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::F1 => Some("f1"),
        Key::F2 => Some("f2"),
        Key::F3 => Some("f3"),
        Key::F4 => Some("f4"),
        Key::F5 => Some("f5"),
        Key::F6 => Some("f6"),
        Key::F7 => Some("f7"),
        Key::F8 => Some("f8"),
        Key::F9 => Some("f9"),
        Key::F10 => Some("f10"),
        Key::F11 => Some("f11"),
        Key::F12 => Some("f12"),
        Key::F13 => Some("f13"),
        Key::F14 => Some("f14"),
        Key::F15 => Some("f15"),
        Key::F16 => Some("f16"),
        Key::F17 => Some("f17"),
        Key::F18 => Some("f18"),
        Key::F19 => Some("f19"),
        Key::F20 => Some("f20"),
        Key::Enter => Some("enter"),
        Key::Tab => Some("tab"),
        Key::Space => Some("space"),
        Key::Backspace => Some("backspace"),
        Key::Escape => Some("esc"),
        Key::Delete => Some("delete"),
        Key::Insert => Some("insert"),
        Key::Home => Some("home"),
        Key::End => Some("end"),
        Key::PageUp => Some("pageup"),
        Key::PageDown => Some("pagedown"),
        Key::ArrowUp => Some("up"),
        Key::ArrowDown => Some("down"),
        Key::ArrowLeft => Some("left"),
        Key::ArrowRight => Some("right"),
        Key::Comma => Some(","),
        Key::Period => Some("."),
        Key::Slash => Some("/"),
        Key::Backslash => Some("\\"),
        Key::Semicolon => Some(";"),
        Key::Quote => Some("'"),
        Key::Minus => Some("-"),
        Key::Equals => Some("="),
        Key::OpenBracket => Some("["),
        Key::CloseBracket => Some("]"),
        Key::Backtick => Some("`"),
        _ => None,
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

#[allow(clippy::too_many_arguments)]
fn render_stick_editor(
    ui: &mut egui::Ui,
    id_prefix: &str,
    is_left_stick: bool,
    title: &str,
    stick: &mut StickConfig,
    default_dz: f32,
    live_pos: (f32, f32),
    active_capture: Option<&CaptureTarget>,
    active_manual: Option<&CaptureTarget>,
    pending_start_capture: &mut Option<CaptureTarget>,
    pending_cancel_capture: &mut bool,
    pending_manual_toggle: &mut Option<CaptureTarget>,
    cancel_rect: &mut Option<egui::Rect>,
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
                        .num_columns(4)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            render_direction_input(
                                ui,
                                "上 (Up)：",
                                CaptureTarget::StickDir {
                                    left: is_left_stick,
                                    dir: StickDir::Up,
                                },
                                up,
                                active_capture,
                                active_manual,
                                pending_start_capture,
                                pending_cancel_capture,
                                pending_manual_toggle,
                                cancel_rect,
                            );
                            render_direction_input(
                                ui,
                                "下 (Down)：",
                                CaptureTarget::StickDir {
                                    left: is_left_stick,
                                    dir: StickDir::Down,
                                },
                                down,
                                active_capture,
                                active_manual,
                                pending_start_capture,
                                pending_cancel_capture,
                                pending_manual_toggle,
                                cancel_rect,
                            );
                            render_direction_input(
                                ui,
                                "左 (Left)：",
                                CaptureTarget::StickDir {
                                    left: is_left_stick,
                                    dir: StickDir::Left,
                                },
                                left,
                                active_capture,
                                active_manual,
                                pending_start_capture,
                                pending_cancel_capture,
                                pending_manual_toggle,
                                cancel_rect,
                            );
                            render_direction_input(
                                ui,
                                "右 (Right)：",
                                CaptureTarget::StickDir {
                                    left: is_left_stick,
                                    dir: StickDir::Right,
                                },
                                right,
                                active_capture,
                                active_manual,
                                pending_start_capture,
                                pending_cancel_capture,
                                pending_manual_toggle,
                                cancel_rect,
                            );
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

#[allow(clippy::too_many_arguments)]
fn render_direction_input(
    ui: &mut egui::Ui,
    label: &str,
    target: CaptureTarget,
    slot: &mut Option<String>,
    active_capture: Option<&CaptureTarget>,
    active_manual: Option<&CaptureTarget>,
    pending_start_capture: &mut Option<CaptureTarget>,
    pending_cancel_capture: &mut bool,
    pending_manual_toggle: &mut Option<CaptureTarget>,
    cancel_rect: &mut Option<egui::Rect>,
) {
    ui.label(label);
    let current = slot.clone().unwrap_or_default();
    let is_this_capturing = active_capture == Some(&target);
    let is_this_manual = active_manual == Some(&target);

    if is_this_capturing {
        let btn = egui::Button::new(RichText::new("請按下按鍵...").color(Color32::WHITE).strong())
            .fill(Color32::from_rgb(35, 95, 165))
            .stroke(Stroke::new(1.5, Color32::from_rgb(110, 195, 255)));
        ui.add_sized([155.0, 24.0], btn);
    } else if is_this_manual {
        let mut text = current.clone();
        let resp = ui.add_sized(
            [155.0, 24.0],
            egui::TextEdit::singleline(&mut text).hint_text("未綁定"),
        );
        if resp.changed() {
            if text.trim().is_empty() {
                *slot = None;
            } else {
                *slot = Some(text);
            }
        }
        if resp.lost_focus() {
            *pending_manual_toggle = Some(target.clone());
        }
    } else {
        let display = if current.is_empty() {
            RichText::new("點擊設定...").color(Color32::from_gray(120))
        } else {
            RichText::new(&current)
                .monospace()
                .color(Color32::from_gray(235))
        };
        let btn = egui::Button::new(display)
            .fill(Color32::from_gray(32))
            .stroke(Stroke::new(1.0, Color32::from_gray(68)));
        if ui
            .add_sized([155.0, 24.0], btn)
            .on_hover_text("點擊後直接按下鍵盤、滑鼠或滾輪進行綁定")
            .clicked()
        {
            *pending_start_capture = Some(target.clone());
        }
    }

    if is_this_capturing {
        let resp = ui.button("取消");
        *cancel_rect = Some(resp.rect);
        if resp.clicked() {
            *pending_cancel_capture = true;
        }
    } else if ui
        .button(if is_this_manual { "完成" } else { "✎" })
        .on_hover_text("手動輸入文字")
        .clicked()
    {
        *pending_manual_toggle = Some(target);
    }

    let current_after = slot.as_deref().unwrap_or("");
    render_validation_badge(ui, current_after);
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
