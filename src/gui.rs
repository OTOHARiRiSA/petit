use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Color32, CornerRadius, Event, Key, Modifiers, PointerButton, Pos2, RichText, Sense,
    Stroke, Vec2,
};

use crate::config::{
    AppConfig, BUTTON_SPECS, BuiltinProfile, Config, RawConfig, StickConfig, SwitchRule,
    ThemePreference, parse_action,
};
use crate::engine::{EngineStatus, MapperEngine};
use crate::i18n::{Locale, Strings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Buttons,
    Sticks,
    General,
    FastSwitch,
    TomlPreview,
    Preferences,
    About,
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

#[derive(Default)]
struct TourTargets {
    builtin_profiles: Option<egui::Rect>,
    toml_tab: Option<egui::Rect>,
    first_binding: Option<egui::Rect>,
    save_apply: Option<egui::Rect>,
    fast_switch_enable: Option<egui::Rect>,
    toggle_mapping: Option<egui::Rect>,
}

fn quick_actions(t: &'static Strings) -> [(&'static str, &'static str); 19] {
    [
        (t.qa_mouse_left, "mouse:left"),
        (t.qa_mouse_right, "mouse:right"),
        (t.qa_mouse_middle, "mouse:middle"),
        (t.qa_mouse_back, "mouse:back"),
        (t.qa_mouse_forward, "mouse:forward"),
        (t.qa_scroll_up, "scroll:up"),
        (t.qa_scroll_down, "scroll:down"),
        (t.qa_scroll_left, "scroll:left"),
        (t.qa_scroll_right, "scroll:right"),
        (t.qa_space, "key:space"),
        (t.qa_enter, "key:enter"),
        (t.qa_esc, "key:esc"),
        (t.qa_shift, "key:shift"),
        (t.qa_ctrl, "key:ctrl"),
        (t.qa_tab, "key:tab"),
        (t.qa_alt_tab, "combo:alt+tab"),
        (t.qa_copy, "combo:ctrl+c"),
        (t.qa_paste, "combo:ctrl+v"),
        (t.preset_clear, ""),
    ]
}

pub fn run_gui(cli_keymap_path: Option<PathBuf>, debug: bool) -> Result<(), String> {
    let app_config_path = AppConfig::default_path();
    let (app_config, app_cfg_warn) = AppConfig::load_or_default(&app_config_path);
    let loc = app_config.language;

    let keymap_path = app_config.resolve_keymap_path(cli_keymap_path);

    let path_display = keymap_path.display().to_string();
    let (mut raw_config, mut startup_notice) = if keymap_path.exists() {
        match RawConfig::from_file(&keymap_path) {
            Ok(cfg) => (
                cfg,
                Some(Notice {
                    kind: NoticeKind::Info,
                    text: loc.text().notice_loaded(loc, &path_display),
                }),
            ),
            Err(e) => (
                RawConfig::recommended(),
                Some(Notice {
                    kind: NoticeKind::Error,
                    text: loc.text().notice_load_fallback(loc, &e.to_string()),
                }),
            ),
        }
    } else {
        (
            RawConfig::recommended(),
            Some(Notice {
                kind: NoticeKind::Info,
                text: loc.text().notice_missing_default(loc, &path_display),
            }),
        )
    };

    if let Some(warn) = app_cfg_warn {
        startup_notice = Some(Notice {
            kind: NoticeKind::Error,
            text: warn,
        });
    }

    if debug {
        raw_config.general.log_events = true;
    }

    let auto_start = app_config.auto_start_mapping;
    let validated = Config::try_from_raw(raw_config.clone())
        .unwrap_or_else(|_| Config::try_from_raw(RawConfig::recommended()).expect("default valid"));

    let engine = MapperEngine::start(
        validated,
        auto_start,
        app_config.auto_switch_enabled,
        app_config.switch_rules.clone(),
    );

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("petit")
        .with_inner_size([900.0, 680.0])
        .with_min_inner_size([660.0, 480.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "petit",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            apply_theme_and_scale(&cc.egui_ctx, app_config.theme, app_config.ui_scale);
            let initial_theme = app_config.theme;
            let initial_scale = app_config.ui_scale;
            let initial_onboarding = if app_config.onboarding_completed {
                None
            } else {
                Some(0)
            };
            Ok(Box::new(PetitApp {
                app_config_path,
                app_config,
                config_path_text: keymap_path.to_string_lossy().to_string(),
                raw: raw_config.clone(),
                saved_raw: raw_config,
                engine,
                tab: Tab::Buttons,
                notice: startup_notice,
                capture: None,
                manual_edit: None,
                cancel_capture_rect: None,
                applied_theme: initial_theme,
                applied_scale: initial_scale,
                onboarding_step: initial_onboarding,
                tour_targets: TourTargets::default(),
            }))
        }),
    )
    .map_err(|e| format!("Failed to start petit GUI: {e}"))
}

fn configure_fonts(ctx: &egui::Context) {
    // Load Simplified Chinese + Japanese system fallback fonts on Windows so all three
    // locales (zh-CN, ja-JP, en-US) render crisply without missing glyphs.
    #[cfg(target_os = "windows")]
    {
        let mut fonts = egui::FontDefinitions::default();
        let mut added = Vec::new();

        let cn_candidates = [
            ("cjk_cn", r"C:\Windows\Fonts\msyh.ttc"),
            ("cjk_cn", r"C:\Windows\Fonts\simhei.ttf"),
            ("cjk_cn", r"C:\Windows\Fonts\msjh.ttc"),
        ];
        for (name, path) in cn_candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
                added.push(name.to_owned());
                break;
            }
        }

        let jp_candidates = [
            ("cjk_jp", r"C:\Windows\Fonts\YuGothM.ttc"),
            ("cjk_jp", r"C:\Windows\Fonts\meiryo.ttc"),
            ("cjk_jp", r"C:\Windows\Fonts\msgothic.ttc"),
        ];
        for (name, path) in jp_candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
                added.push(name.to_owned());
                break;
            }
        }

        if !added.is_empty() {
            for font_name in &added {
                if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    prop.push(font_name.clone());
                }
                if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    mono.push(font_name.clone());
                }
            }
            ctx.set_fonts(fonts);
        }
    }
}

fn apply_theme_and_scale(ctx: &egui::Context, theme: ThemePreference, ui_scale: f32) {
    let egui_theme = match theme {
        ThemePreference::Dark => {
            ctx.set_visuals(egui::Visuals::dark());
            egui::Theme::Dark
        }
        ThemePreference::Light => {
            ctx.set_visuals(egui::Visuals::light());
            egui::Theme::Light
        }
    };

    ctx.style_mut_of(egui_theme, |style| {
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 10.0;
        style.spacing.scroll.bar_inner_margin = 4.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
    });

    ctx.set_zoom_factor(ui_scale.clamp(0.8, 1.6));
}

struct PetitApp {
    app_config_path: PathBuf,
    app_config: AppConfig,
    config_path_text: String,
    raw: RawConfig,
    saved_raw: RawConfig,
    engine: MapperEngine,
    tab: Tab,
    notice: Option<Notice>,
    capture: Option<CaptureState>,
    manual_edit: Option<CaptureTarget>,
    cancel_capture_rect: Option<egui::Rect>,
    applied_theme: ThemePreference,
    applied_scale: f32,
    onboarding_step: Option<usize>,
    tour_targets: TourTargets,
}

impl PetitApp {
    fn complete_onboarding(&mut self) {
        self.onboarding_step = None;
        if !self.app_config.onboarding_completed {
            self.app_config.onboarding_completed = true;
            self.save_app_config();
        }
    }
    fn locale(&self) -> Locale {
        self.app_config.language
    }

    fn t(&self) -> &'static Strings {
        self.app_config.language.text()
    }

    fn save_app_config(&mut self) {
        if let Err(e) = self.app_config.save_to_file(&self.app_config_path) {
            let loc = self.locale();
            self.notice = Some(Notice {
                kind: NoticeKind::Error,
                text: loc.text().notice_save_error(loc, &e.to_string()),
            });
        }
    }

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
                let loc = self.locale();
                self.notice = Some(Notice {
                    kind: NoticeKind::Info,
                    text: loc.text().notice_captured(loc, &action),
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
            // 1. Keyboard key press events
            for ev in &i.events {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    if *key == Key::Escape && !modifiers.any() {
                        result = Some(None);
                        return;
                    }
                    if let Some(action) = format_key_with_modifiers(*key, *modifiers) {
                        result = Some(Some(action));
                        return;
                    }
                }
            }

            // 2. Standalone modifier press & release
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

            // 3. Mouse button press (ignore clicking Cancel)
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

            // 4. Scroll wheel (vertical & horizontal / side wheel)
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
        let loc = self.locale();
        let t = loc.text();

        let validated = match Config::try_from_raw(self.raw.clone()) {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: t.notice_validation_error(loc, &e.to_string()),
                });
                return;
            }
        };

        if also_save {
            let path = PathBuf::from(self.config_path_text.trim());
            if path.as_os_str().is_empty() {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: t.notice_empty_path.to_string(),
                });
                return;
            }
            if let Err(e) = self.raw.save_to_file(&path) {
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: t.notice_save_error(loc, &e.to_string()),
                });
                return;
            }
            self.saved_raw = self.raw.clone();
            self.engine.reload_config(validated);
            if self.app_config.remember_keymap_path {
                self.app_config.last_keymap_path = Some(path.to_string_lossy().to_string());
                self.save_app_config();
            }
            self.notice = Some(Notice {
                kind: NoticeKind::Success,
                text: t.notice_saved_applied(loc, &path.display().to_string()),
            });
        } else {
            self.engine.reload_config(validated);
            self.notice = Some(Notice {
                kind: NoticeKind::Success,
                text: t.notice_apply_only.to_string(),
            });
        }
    }

    fn reload_from_disk(&mut self) {
        self.finish_capture(None);
        let path = PathBuf::from(self.config_path_text.trim());
        match RawConfig::from_file(&path) {
            Ok(loaded) => match Config::try_from_raw(loaded.clone()) {
                Ok(validated) => {
                    let loc = self.locale();
                    let t = loc.text();
                    self.raw = loaded.clone();
                    self.saved_raw = loaded;
                    self.engine.reload_config(validated);
                    if self.app_config.remember_keymap_path {
                        self.app_config.last_keymap_path = Some(path.to_string_lossy().to_string());
                        self.save_app_config();
                    }
                    self.notice = Some(Notice {
                        kind: NoticeKind::Success,
                        text: t.notice_reloaded(loc, &path.display().to_string()),
                    });
                }
                Err(e) => {
                    let loc = self.locale();
                    self.notice = Some(Notice {
                        kind: NoticeKind::Error,
                        text: loc.text().notice_validation_error(loc, &e.to_string()),
                    });
                }
            },
            Err(e) => {
                let loc = self.locale();
                self.notice = Some(Notice {
                    kind: NoticeKind::Error,
                    text: loc.text().notice_load_error(loc, &e.to_string()),
                });
            }
        }
    }

    fn reset_default(&mut self) {
        self.finish_capture(None);
        self.raw = RawConfig::recommended();
        let t = self.t();
        self.notice = Some(Notice {
            kind: NoticeKind::Info,
            text: t.notice_reset_default.to_string(),
        });
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let loc = self.locale();
        let t = loc.text();
        let dark = ui.visuals().dark_mode;

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let brand_color = if dark {
                Color32::from_rgb(130, 195, 255)
            } else {
                Color32::from_rgb(30, 100, 190)
            };
            ui.label(RichText::new("petit").size(22.0).strong().color(brand_color));
            ui.label(RichText::new(t.app_subtitle).size(13.0).weak());

            ui.separator();

            let (dot_color, status_text) = if status.error.is_some() {
                (Color32::from_rgb(225, 70, 70), t.status_error)
            } else if self.capture.is_some() {
                (Color32::from_rgb(65, 175, 240), t.status_capturing)
            } else if status.enabled {
                (Color32::from_rgb(60, 190, 110), t.status_running)
            } else {
                (Color32::from_rgb(220, 165, 45), t.status_paused)
            };
            ui.label(
                RichText::new(format!("● {status_text}"))
                    .color(dot_color)
                    .strong(),
            );

            let connected_count = status.gamepads.iter().filter(|g| g.connected).count();
            if connected_count > 0 {
                let gp_color = if dark {
                    Color32::from_rgb(130, 215, 170)
                } else {
                    Color32::from_rgb(30, 130, 80)
                };
                ui.label(
                    RichText::new(t.connected_gamepads(loc, connected_count)).color(gp_color),
                );
            } else {
                ui.label(RichText::new(t.no_gamepad).weak());
            }

            if let Some(ref active_prof) = status.active_switch_profile {
                ui.separator();
                let prof_color = if dark {
                    Color32::from_rgb(185, 150, 255)
                } else {
                    Color32::from_rgb(110, 60, 195)
                };
                ui.label(
                    RichText::new(format!("⚡ {active_prof}"))
                        .color(prof_color)
                        .strong(),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let toggle_label = if status.enabled {
                    t.btn_pause
                } else {
                    t.btn_start
                };
                let toggle_resp = ui.button(RichText::new(toggle_label).strong());
                self.tour_targets.toggle_mapping = Some(toggle_resp.rect);
                if toggle_resp.clicked() {
                    self.finish_capture(None);
                    self.engine.set_enabled(!status.enabled);
                }
            });
        });

        ui.add_space(6.0);

        // Config file bar
        ui.horizontal_wrapped(|ui| {
            ui.label(t.label_config_file);
            ui.add_sized(
                [240.0, 22.0],
                egui::TextEdit::singleline(&mut self.config_path_text).hint_text("config.toml"),
            );
            if ui.button(t.btn_load).clicked() {
                self.reload_from_disk();
            }
            if ui.button(t.btn_apply).clicked() {
                self.apply_config(false);
            }
            let save_resp = ui.button(RichText::new(t.btn_save_apply).strong());
            self.tour_targets.save_apply = Some(save_resp.rect);
            if save_resp.clicked() {
                self.apply_config(true);
            }
            if ui.button(t.btn_reset_default).clicked() {
                self.reset_default();
            }
            let prof_menu_resp = ui.menu_button(t.menu_builtin_profiles, |ui| {
                if ui.button(t.profile_desktop_label).clicked() {
                    self.finish_capture(None);
                    self.raw = RawConfig::desktop_preset();
                    self.apply_config(false);
                    self.engine.set_enabled(true);
                    ui.close();
                }
                if ui.button(t.profile_navigation_label).clicked() {
                    self.finish_capture(None);
                    self.raw = RawConfig::navigation_preset();
                    self.apply_config(false);
                    self.engine.set_enabled(true);
                    ui.close();
                }
                ui.separator();
                if ui.button(t.profile_disabled_label).clicked() {
                    self.finish_capture(None);
                    self.engine.set_enabled(false);
                    ui.close();
                }
            });
            self.tour_targets.builtin_profiles = Some(prof_menu_resp.response.rect);
            if self.is_dirty() {
                let unsaved_color = if dark {
                    Color32::from_rgb(245, 190, 90)
                } else {
                    Color32::from_rgb(190, 115, 15)
                };
                ui.label(RichText::new(t.badge_unsaved).color(unsaved_color).small());
            }
        });

        // Engine error or notice banner
        if let Some(err) = &status.error {
            ui.add_space(4.0);
            ui.colored_label(Color32::from_rgb(230, 80, 80), format!("⚠ {err}"));
        } else if let Some(notice) = &self.notice {
            ui.add_space(4.0);
            let color = match (notice.kind, dark) {
                (NoticeKind::Info, true) => Color32::from_rgb(150, 195, 240),
                (NoticeKind::Info, false) => Color32::from_rgb(35, 105, 175),
                (NoticeKind::Success, true) => Color32::from_rgb(100, 220, 145),
                (NoticeKind::Success, false) => Color32::from_rgb(30, 140, 75),
                (NoticeKind::Error, _) => Color32::from_rgb(230, 80, 80),
            };
            ui.colored_label(color, &notice.text);
        }

        ui.add_space(6.0);
        ui.separator();

        // Navigation tabs
        ui.horizontal_wrapped(|ui| {
            for (tab_id, label) in [
                (Tab::Buttons, t.tab_buttons),
                (Tab::Sticks, t.tab_sticks),
                (Tab::General, t.tab_general),
                (Tab::FastSwitch, t.tab_fast_switch),
                (Tab::TomlPreview, t.tab_toml),
            ] {
                let resp = ui.selectable_value(&mut self.tab, tab_id, label);
                if tab_id == Tab::TomlPreview {
                    self.tour_targets.toml_tab = Some(resp.rect);
                }
                if resp.clicked() {
                    self.finish_capture(None);
                }
            }
            ui.separator();
            for (tab_id, label) in [
                (Tab::Preferences, t.tab_preferences),
                (Tab::About, t.tab_about),
            ] {
                if ui.selectable_value(&mut self.tab, tab_id, label).clicked() {
                    self.finish_capture(None);
                }
            }
        });
        ui.add_space(2.0);
    }

    fn render_buttons_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let t = self.t();
        ui.label(RichText::new(t.buttons_hint).small().weak());
        ui.add_space(8.0);

        let groups = [
            ("Face", t.group_face),
            ("Triggers", t.group_triggers),
            ("D-Pad", t.group_dpad),
            ("Menu & Sticks", t.group_menu_sticks),
        ];

        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();
        let presets = quick_actions(t);
        let dark = ui.visuals().dark_mode;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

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
                                    Color32::from_rgb(65, 200, 245)
                                } else if dark {
                                    Color32::from_gray(80)
                                } else {
                                    Color32::from_gray(180)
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
                                        RichText::new(t.capture_prompt)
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
                                            .hint_text(t.manual_input_hint),
                                    );
                                    if resp.changed() {
                                        self.set_target_action(&target, val);
                                    }
                                    if resp.lost_focus() {
                                        self.manual_edit = None;
                                    }
                                } else {
                                    let display_text = if current_val.is_empty() {
                                        RichText::new(t.click_to_bind).weak()
                                    } else {
                                        RichText::new(&current_val).monospace()
                                    };
                                    let btn = egui::Button::new(display_text)
                                        .fill(ui.visuals().extreme_bg_color)
                                        .stroke(ui.visuals().widgets.inactive.bg_stroke);
                                    let slot_resp = ui
                                        .add_sized([240.0, 24.0], btn)
                                        .on_hover_text(t.click_to_bind_tooltip);
                                    if key == "South" {
                                        self.tour_targets.first_binding = Some(slot_resp.rect);
                                    }
                                    if slot_resp.clicked() {
                                        self.start_capture(target.clone(), status.enabled);
                                    }
                                }

                                // Manual edit or Cancel button
                                if is_this_capturing {
                                    let cancel_resp = ui.button(t.btn_cancel);
                                    self.cancel_capture_rect = Some(cancel_resp.rect);
                                    if cancel_resp.clicked() {
                                        self.finish_capture(None);
                                    }
                                } else if ui
                                    .button(if is_this_manual { t.btn_done } else { "✎" })
                                    .on_hover_text(t.tooltip_manual_edit)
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
                                ui.menu_button(t.menu_presets, |ui| {
                                    for &(preset_label, preset_val) in &presets {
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
        let loc = self.locale();
        let t = loc.text();
        let default_dz = self.raw.general.deadzone;
        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();
        let wide = ui.available_width() >= 680.0;

        let mut pending_start_capture: Option<CaptureTarget> = None;
        let mut pending_cancel_capture = false;
        let mut pending_manual_toggle: Option<CaptureTarget> = None;
        let mut cancel_rect = self.cancel_capture_rect;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

                if wide {
                    ui.columns(2, |cols| {
                        render_stick_editor(
                            &mut cols[0],
                            loc,
                            "left_stick",
                            true,
                            t.left_stick_title,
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
                            loc,
                            "right_stick",
                            false,
                            t.right_stick_title,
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
                        loc,
                        "left_stick",
                        true,
                        t.left_stick_title,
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
                        loc,
                        "right_stick",
                        false,
                        t.right_stick_title,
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
        let t = self.t();
        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

                egui::Grid::new("general_settings_grid")
                    .num_columns(2)
                    .spacing([18.0, 10.0])
                    .show(ui, |ui| {
                        ui.label(t.label_poll_rate);
                        ui.add(
                            egui::Slider::new(&mut self.raw.general.poll_rate_hz, 30..=500)
                                .suffix(" Hz"),
                        );
                        ui.end_row();

                        ui.label(t.label_default_deadzone);
                        ui.add(
                            egui::Slider::new(&mut self.raw.general.deadzone, 0.0..=0.5)
                                .fixed_decimals(2),
                        );
                        ui.end_row();

                        ui.label(t.label_trigger_threshold);
                        ui.add(
                            egui::Slider::new(&mut self.raw.triggers.threshold, 0.05..=0.95)
                                .fixed_decimals(2),
                        );
                        ui.end_row();

                        ui.label(t.label_target_gamepad);
                        let selected_label = match self.raw.general.gamepad_index {
                            None => t.all_gamepads.to_string(),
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
                                    t.all_gamepads,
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

                        ui.label(t.label_log_events);
                        ui.checkbox(&mut self.raw.general.log_events, t.checkbox_log_events);
                        ui.end_row();
                    });

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new(t.section_detected_gamepads).strong().size(14.0));
                ui.add_space(4.0);
                if status.gamepads.is_empty() {
                    ui.label(RichText::new(t.no_gamepads_detected).weak());
                } else {
                    for gp in &status.gamepads {
                        let badge = if gp.connected {
                            t.badge_connected
                        } else {
                            t.badge_disconnected
                        };
                        let color = if gp.connected {
                            Color32::from_rgb(65, 195, 115)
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
                ui.label(RichText::new(t.section_live_events).strong().size(14.0));
                ui.add_space(4.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_min_height(130.0);
                    ui.set_width(ui.available_width());
                    if status.recent_events.is_empty() {
                        ui.label(RichText::new(t.no_events_yet).weak().small());
                    } else {
                        for line in status.recent_events.iter().rev().take(12) {
                            ui.label(RichText::new(line).monospace().small());
                        }
                    }
                });
            });
    }

    fn render_fast_switch_tab(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let t = self.t();
        let dark = ui.visuals().dark_mode;
        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();
        let prev_enabled = self.app_config.auto_switch_enabled;
        let prev_rules = self.app_config.switch_rules.clone();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

                ui.label(RichText::new(t.fs_title).strong().size(18.0));
                ui.label(RichText::new(t.fs_subtitle).weak());
                ui.add_space(10.0);

                // Master switch + Live foreground info card
                egui::Frame::group(ui.style())
                    .inner_margin(12.0)
                    .corner_radius(CornerRadius::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let fs_cb_resp = ui.checkbox(
                            &mut self.app_config.auto_switch_enabled,
                            RichText::new(t.fs_enable).strong(),
                        );
                        self.tour_targets.fast_switch_enable = Some(fs_cb_resp.rect);
                        ui.add_space(6.0);

                        ui.horizontal_wrapped(|ui| {
                            ui.label(t.fs_active_profile);
                            let (label, color) = match &status.active_switch_profile {
                                Some(p) => (
                                    p.as_str(),
                                    if dark {
                                        Color32::from_rgb(185, 150, 255)
                                    } else {
                                        Color32::from_rgb(110, 60, 195)
                                    },
                                ),
                                None => (
                                    t.fs_default_profile,
                                    if dark {
                                        Color32::from_rgb(130, 215, 170)
                                    } else {
                                        Color32::from_rgb(30, 130, 80)
                                    },
                                ),
                            };
                            ui.label(RichText::new(label).color(color).strong());
                        });

                        ui.horizontal_wrapped(|ui| {
                            ui.label(t.fs_last_app);
                            if let Some(ref ext) = status.last_external_app {
                                ui.label(RichText::new(&ext.process_name).monospace().strong());
                                if !ext.window_title.is_empty() {
                                    ui.label(
                                        RichText::new(format!("— {}", ext.window_title))
                                            .small()
                                            .weak(),
                                    );
                                }
                            } else {
                                ui.label(RichText::new(t.fs_no_app_yet).small().weak());
                            }
                        });

                        if let Some(ref err) = status.switch_error {
                            ui.add_space(4.0);
                            ui.colored_label(
                                Color32::from_rgb(235, 85, 85),
                                format!("⚠ {err}"),
                            );
                        }
                    });

                ui.add_space(10.0);

                // Action buttons
                ui.horizontal(|ui| {
                    if ui.button(t.fs_btn_add_rule).clicked() {
                        self.app_config.switch_rules.push(SwitchRule::default());
                    }
                    let has_last = status.last_external_app.is_some();
                    if ui
                        .add_enabled(has_last, egui::Button::new(t.fs_btn_add_from_last))
                        .clicked()
                    {
                        if let Some(ref ext) = status.last_external_app {
                            let stem = ext
                                .process_name
                                .strip_suffix(".exe")
                                .or_else(|| ext.process_name.strip_suffix(".EXE"))
                                .unwrap_or(&ext.process_name);
                            self.app_config.switch_rules.push(SwitchRule {
                                name: stem.to_string(),
                                process: ext.process_name.clone(),
                                title_contains: String::new(),
                                config_path: BuiltinProfile::Disabled.token().to_string(),
                                enabled: true,
                            });
                        }
                    }
                });

                ui.add_space(8.0);

                if self.app_config.switch_rules.is_empty() {
                    ui.label(RichText::new(t.fs_empty_rules).weak());
                } else {
                    let mut remove_idx: Option<usize> = None;
                    let mut move_up: Option<usize> = None;
                    let mut move_down: Option<usize> = None;
                    let total = self.app_config.switch_rules.len();

                    egui::Grid::new("fast_switch_rules_grid")
                        .num_columns(7)
                        .spacing([8.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("");
                            ui.label(RichText::new(t.fs_col_name).strong().small());
                            ui.label(RichText::new(t.fs_col_process).strong().small());
                            ui.label(RichText::new(t.fs_col_title).strong().small());
                            ui.label(RichText::new(t.fs_col_config).strong().small());
                            ui.label("");
                            ui.label("");
                            ui.end_row();

                            for (idx, rule) in self.app_config.switch_rules.iter_mut().enumerate() {
                                ui.checkbox(&mut rule.enabled, "");
                                ui.add_sized(
                                    [105.0, 22.0],
                                    egui::TextEdit::singleline(&mut rule.name)
                                        .hint_text("Browser"),
                                );
                                ui.add_sized(
                                    [145.0, 22.0],
                                    egui::TextEdit::singleline(&mut rule.process)
                                        .hint_text("chrome.exe"),
                                );
                                ui.add_sized(
                                    [135.0, 22.0],
                                    egui::TextEdit::singleline(&mut rule.title_contains)
                                        .hint_text("YouTube"),
                                );
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [145.0, 22.0],
                                        egui::TextEdit::singleline(&mut rule.config_path)
                                            .hint_text("builtin:disabled / game.toml"),
                                    );
                                    ui.menu_button("▾", |ui| {
                                        for (label, tok) in [
                                            (
                                                t.profile_desktop_label,
                                                BuiltinProfile::Desktop.token(),
                                            ),
                                            (
                                                t.profile_navigation_label,
                                                BuiltinProfile::Navigation.token(),
                                            ),
                                            (
                                                t.profile_disabled_label,
                                                BuiltinProfile::Disabled.token(),
                                            ),
                                        ] {
                                            if ui.button(label).clicked() {
                                                rule.config_path = tok.to_string();
                                                ui.close();
                                            }
                                        }
                                    });
                                });

                                // File existence or built-in profile indicator
                                let p = rule.config_path.trim();
                                if p.is_empty() {
                                    ui.label(RichText::new("—").weak());
                                } else if BuiltinProfile::parse_token(p).is_some()
                                    || std::path::Path::new(p).exists()
                                {
                                    ui.label(
                                        RichText::new("✓")
                                            .color(Color32::from_rgb(65, 195, 115)),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new("⚠")
                                            .color(Color32::from_rgb(235, 175, 55)),
                                    )
                                    .on_hover_text(format!("File not found: {p}"));
                                }

                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(idx > 0, egui::Button::new("↑"))
                                        .clicked()
                                    {
                                        move_up = Some(idx);
                                    }
                                    if ui
                                        .add_enabled(idx + 1 < total, egui::Button::new("↓"))
                                        .clicked()
                                    {
                                        move_down = Some(idx);
                                    }
                                    if ui.button("✕").clicked() {
                                        remove_idx = Some(idx);
                                    }
                                });
                                ui.end_row();
                            }
                        });

                    if let Some(i) = move_up {
                        self.app_config.switch_rules.swap(i, i - 1);
                    } else if let Some(i) = move_down {
                        self.app_config.switch_rules.swap(i, i + 1);
                    } else if let Some(i) = remove_idx {
                        self.app_config.switch_rules.remove(i);
                    }
                }

                ui.add_space(10.0);
                ui.label(RichText::new(t.fs_hint_priority).small().weak());
            });

        if self.app_config.auto_switch_enabled != prev_enabled
            || self.app_config.switch_rules != prev_rules
        {
            self.save_app_config();
            self.engine.update_switch_rules(
                self.app_config.auto_switch_enabled,
                self.app_config.switch_rules.clone(),
            );
        }
    }

    fn render_toml_preview_tab(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let preview = match self.raw.to_toml_string() {
            Ok(s) => s,
            Err(e) => format!("# TOML error: {e}"),
        };

        ui.horizontal(|ui| {
            ui.label(t.toml_preview_title);
            if ui.button(t.btn_copy_toml).clicked() {
                ui.ctx().copy_text(preview.clone());
                self.notice = Some(Notice {
                    kind: NoticeKind::Success,
                    text: t.notice_copied_toml.to_string(),
                });
            }
        });
        ui.add_space(6.0);

        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);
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

    fn render_preferences_tab(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();
        let prev_app_cfg = self.app_config.clone();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

                ui.label(RichText::new(t.pref_title).strong().size(18.0));
                ui.label(RichText::new(t.pref_subtitle).weak());
                ui.add_space(12.0);

                egui::Frame::group(ui.style())
                    .inner_margin(14.0)
                    .corner_radius(CornerRadius::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Grid::new("preferences_grid")
                            .num_columns(2)
                            .spacing([20.0, 12.0])
                            .show(ui, |ui| {
                                ui.label(t.pref_language);
                                egui::ComboBox::from_id_salt("pref_language_combo")
                                    .selected_text(self.app_config.language.display_name())
                                    .show_ui(ui, |ui| {
                                        for loc in Locale::ALL {
                                            ui.selectable_value(
                                                &mut self.app_config.language,
                                                loc,
                                                loc.display_name(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(t.pref_theme);
                                ui.horizontal(|ui| {
                                    ui.selectable_value(
                                        &mut self.app_config.theme,
                                        ThemePreference::Dark,
                                        t.theme_dark,
                                    );
                                    ui.selectable_value(
                                        &mut self.app_config.theme,
                                        ThemePreference::Light,
                                        t.theme_light,
                                    );
                                });
                                ui.end_row();

                                ui.label(t.pref_ui_scale);
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Slider::new(
                                            &mut self.app_config.ui_scale,
                                            0.85..=1.50,
                                        )
                                        .fixed_decimals(2)
                                        .suffix("x"),
                                    );
                                    if (self.app_config.ui_scale - 1.0).abs() > 0.01
                                        && ui.button("1.00x").clicked()
                                    {
                                        self.app_config.ui_scale = 1.0;
                                    }
                                });
                                ui.end_row();

                                ui.label(t.pref_auto_start);
                                ui.checkbox(
                                    &mut self.app_config.auto_start_mapping,
                                    t.pref_auto_start_desc,
                                );
                                ui.end_row();

                                ui.label(t.pref_side_wheel);
                                ui.checkbox(
                                    &mut self.app_config.side_wheel_scroll,
                                    t.pref_side_wheel_desc,
                                );
                                ui.end_row();

                                ui.label(t.pref_remember_path);
                                if ui
                                    .checkbox(
                                        &mut self.app_config.remember_keymap_path,
                                        t.pref_remember_path_desc,
                                    )
                                    .changed()
                                {
                                    if self.app_config.remember_keymap_path {
                                        let p = self.config_path_text.trim();
                                        if !p.is_empty() {
                                            self.app_config.last_keymap_path = Some(p.to_string());
                                        }
                                    } else {
                                        self.app_config.last_keymap_path = None;
                                    }
                                }
                                ui.end_row();

                                ui.label(t.pref_app_config_path);
                                ui.label(
                                    RichText::new(self.app_config_path.display().to_string())
                                        .monospace()
                                        .small()
                                        .weak(),
                                );
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        if ui.button(t.pref_btn_reset).clicked() {
                            let last_path = self.app_config.last_keymap_path.clone();
                            self.app_config = AppConfig {
                                last_keymap_path: last_path,
                                ..Default::default()
                            };
                        }
                    });

                ui.add_space(10.0);
                ui.label(RichText::new(t.pref_save_hint).small().weak());
            });

        if self.app_config != prev_app_cfg {
            self.save_app_config();
        }
    }

    fn render_about_tab(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let dark = ui.visuals().dark_mode;
        let side_scroll_on = self.app_config.side_wheel_scroll && self.capture.is_none();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                forward_side_wheel_to_vertical(ui, side_scroll_on);

                egui::Frame::group(ui.style())
                    .inner_margin(16.0)
                    .corner_radius(CornerRadius::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let brand_color = if dark {
                            Color32::from_rgb(130, 195, 255)
                        } else {
                            Color32::from_rgb(30, 100, 190)
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("petit")
                                    .size(28.0)
                                    .strong()
                                    .color(brand_color),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} v{}",
                                    t.about_version,
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .monospace()
                                .weak(),
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(t.about_tagline).strong().size(14.0));
                        ui.add_space(6.0);
                        ui.label(t.about_description);
                    });

                ui.add_space(12.0);

                egui::Frame::group(ui.style())
                    .inner_margin(14.0)
                    .corner_radius(CornerRadius::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(t.about_features_title).strong().size(14.0));
                        ui.add_space(4.0);
                        for item in t.about_features {
                            ui.label(format!("• {item}"));
                        }
                    });

                ui.add_space(10.0);

                egui::Frame::group(ui.style())
                    .inner_margin(14.0)
                    .corner_radius(CornerRadius::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(t.about_shortcuts_title).strong().size(14.0));
                        ui.add_space(4.0);
                        for tip in t.about_shortcuts {
                            ui.label(format!("• {tip}"));
                        }
                    });

                ui.add_space(10.0);

                egui::Frame::group(ui.style())
                    .inner_margin(14.0)
                    .corner_radius(CornerRadius::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(t.about_tech_title).strong().size(14.0));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Rust · gilrs (Gamepad) · enigo (Keyboard & Mouse) · eframe / egui (GUI) · ratatui (TUI) · serde + toml",
                            )
                            .monospace()
                            .small(),
                        );
                    });

                ui.add_space(10.0);
                if ui.button(t.btn_replay_onboarding).clicked() {
                    self.onboarding_step = Some(0);
                }
            });
    }

    fn render_onboarding_overlay(&mut self, ctx: &egui::Context) {
        const TOTAL_STEPS: usize = 6;
        let Some(step) = self.onboarding_step else {
            return;
        };

        // Allow Esc to skip onboarding immediately
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.complete_onboarding();
            return;
        }

        let target_rect = match step {
            0 => self.tour_targets.builtin_profiles,
            1 => self.tour_targets.toml_tab,
            2 => self.tour_targets.first_binding,
            3 => self.tour_targets.save_apply,
            4 => self.tour_targets.fast_switch_enable,
            _ => self.tour_targets.toggle_mapping,
        };

        let screen = ctx.content_rect();
        let spot = target_rect
            .map(|r| r.expand(6.0).intersect(screen))
            .unwrap_or_else(|| egui::Rect::from_center_size(screen.center(), Vec2::splat(80.0)));

        let dark = ctx.global_style().visuals.dark_mode;
        let accent = if dark {
            Color32::from_rgb(95, 195, 255)
        } else {
            Color32::from_rgb(25, 120, 220)
        };
        let glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85);
        let dim = Color32::from_rgba_unmultiplied(0, 0, 0, 165);

        // 1. Spotlight cutout (4 dimmed rectangles around the real highlighted widget)
        egui::Area::new(egui::Id::unique("onboarding_spotlight"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                let painter = ui.painter();

                // Top
                if spot.min.y > screen.min.y {
                    painter.rect_filled(
                        egui::Rect::from_min_max(screen.min, Pos2::new(screen.max.x, spot.min.y)),
                        CornerRadius::ZERO,
                        dim,
                    );
                }
                // Bottom
                if spot.max.y < screen.max.y {
                    painter.rect_filled(
                        egui::Rect::from_min_max(Pos2::new(screen.min.x, spot.max.y), screen.max),
                        CornerRadius::ZERO,
                        dim,
                    );
                }
                // Left
                if spot.min.x > screen.min.x {
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            Pos2::new(screen.min.x, spot.min.y),
                            Pos2::new(spot.min.x, spot.max.y),
                        ),
                        CornerRadius::ZERO,
                        dim,
                    );
                }
                // Right
                if spot.max.x < screen.max.x {
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            Pos2::new(spot.max.x, spot.min.y),
                            Pos2::new(screen.max.x, spot.max.y),
                        ),
                        CornerRadius::ZERO,
                        dim,
                    );
                }

                // Glowing spotlight border around target widget
                painter.rect_stroke(
                    spot.expand(2.0),
                    CornerRadius::same(8),
                    Stroke::new(4.5, glow),
                    egui::StrokeKind::Outside,
                );
                painter.rect_stroke(
                    spot,
                    CornerRadius::same(6),
                    Stroke::new(2.0, accent),
                    egui::StrokeKind::Outside,
                );
            });

        // 2. Compute floating Callout (Coach Mark) placement near spotlight
        let desired_w: f32 = if step == 1 { 530.0 } else { 370.0 };
        let card_w = desired_w.min((screen.width() - 32.0).max(260.0));
        let est_card_h = match step {
            0 => 195.0,
            1 => 430.0,
            _ => 155.0,
        };
        let arrow_gap = 34.0;
        let place_below = (screen.max.y - spot.max.y) >= (est_card_h + arrow_gap + 14.0);

        let card_x = (spot.center().x - card_w * 0.5)
            .clamp(screen.min.x + 16.0, (screen.max.x - card_w - 16.0).max(screen.min.x + 16.0));
        let card_y = if place_below {
            spot.max.y + arrow_gap
        } else {
            (spot.min.y - arrow_gap - est_card_h).max(screen.min.y + 16.0)
        };

        let loc = self.locale();
        let t = loc.text();
        let (title, body) = match step {
            0 => (t.ob_step1_title, t.ob_step1_body),
            1 => (t.ob_default_cfg_title, t.ob_default_cfg_body),
            2 => (t.ob_step2_title, t.ob_step2_body),
            3 => (t.ob_step3_title, t.ob_step3_body),
            4 => (t.ob_step4_title, t.ob_step4_body),
            _ => (t.ob_step5_title, t.ob_step5_body),
        };

        let mut next_step = Some(step);
        let mut finish_now = false;
        let mut save_prefs = false;

        // 3. Render Callout Card (Coach Mark)
        let callout_resp = egui::Area::new(egui::Id::unique("onboarding_callout"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(card_x, card_y))
            .show(ctx, |ui| {
                let card_bg = if dark {
                    Color32::from_rgb(30, 34, 42)
                } else {
                    Color32::from_rgb(250, 251, 255)
                };
                egui::Frame::NONE
                    .fill(card_bg)
                    .stroke(Stroke::new(1.5, accent))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(14.0)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 2,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                    })
                    .show(ui, |ui| {
                        ui.set_width(card_w - 28.0);

                        // Header: Title + step counter
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(title)
                                    .size(15.5)
                                    .strong()
                                    .color(accent),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{}/{TOTAL_STEPS}", step + 1))
                                            .small()
                                            .monospace()
                                            .weak(),
                                    );
                                },
                            );
                        });

                        ui.add_space(6.0);
                        ui.label(body);

                        // Step 0 quick language switcher inside the coach mark
                        if step == 0 {
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                for l in Locale::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut self.app_config.language,
                                            l,
                                            l.display_name(),
                                        )
                                        .changed()
                                    {
                                        save_prefs = true;
                                    }
                                }
                            });
                        }

                        // Step 1 visual Xbox-style controller diagram for default Desktop layout
                        if step == 1 {
                            ui.add_space(6.0);
                            draw_default_controller_diagram(ui, t);
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);

                        // Footer: Skip | Back & Next / Done
                        ui.horizontal(|ui| {
                            if ui.button(t.ob_btn_skip).clicked() {
                                finish_now = true;
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if step + 1 < TOTAL_STEPS {
                                        if ui
                                            .button(RichText::new(t.ob_btn_next).strong())
                                            .clicked()
                                        {
                                            next_step = Some(step + 1);
                                        }
                                    } else if ui
                                        .button(RichText::new(t.ob_btn_done).strong())
                                        .clicked()
                                    {
                                        finish_now = true;
                                    }

                                    if step > 0 && ui.button(t.ob_btn_prev).clicked() {
                                        next_step = Some(step - 1);
                                    }
                                },
                            );
                        });
                    });
            });

        // 4. Draw leader line + filled arrowhead connecting callout to spotlight target
        let card_rect = callout_resp.response.rect;
        let anchor_x = spot
            .center()
            .x
            .clamp(card_rect.min.x + 22.0, card_rect.max.x - 22.0);
        let (p_start, p_end) = if place_below {
            (
                Pos2::new(anchor_x, card_rect.min.y),
                Pos2::new(spot.center().x, spot.max.y + 4.0),
            )
        } else {
            (
                Pos2::new(anchor_x, card_rect.max.y),
                Pos2::new(spot.center().x, spot.min.y - 4.0),
            )
        };

        let arrow_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("onboarding_arrow"),
        ));
        draw_guide_arrow(&arrow_painter, p_start, p_end, accent);

        if save_prefs {
            self.save_app_config();
        }
        if finish_now {
            self.complete_onboarding();
        } else {
            self.onboarding_step = next_step;
        }
    }
}

impl eframe::App for PetitApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Apply live theme or UI scale changes immediately
        if self.applied_theme != self.app_config.theme
            || (self.applied_scale - self.app_config.ui_scale).abs() > 0.001
        {
            apply_theme_and_scale(ui.ctx(), self.app_config.theme, self.app_config.ui_scale);
            self.applied_theme = self.app_config.theme;
            self.applied_scale = self.app_config.ui_scale;
        }

        // Ensure the active tab matches the current spotlight tour step
        if let Some(step) = self.onboarding_step {
            let desired_tab = match step {
                1 => Tab::TomlPreview,
                4 => Tab::FastSwitch,
                _ => Tab::Buttons,
            };
            self.tab = desired_tab;
        }

        // Reset target rects each frame so spotlight tracks live layout
        self.tour_targets = TourTargets::default();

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
            Tab::FastSwitch => self.render_fast_switch_tab(ui, &status),
            Tab::TomlPreview => self.render_toml_preview_tab(ui),
            Tab::Preferences => self.render_preferences_tab(ui),
            Tab::About => self.render_about_tab(ui),
        });

        // Show spotlight coach-mark onboarding overlay if active
        self.render_onboarding_overlay(ui.ctx());

        // Keep UI live for stick visualizers and button press indicators
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }

    fn on_exit(&mut self) {
        self.engine.shutdown();
    }
}

/// Draws the visual Xbox-style controller diagram for the default `Desktop` profile
/// inside the onboarding coach mark.
fn draw_default_controller_diagram(ui: &mut egui::Ui, t: &'static Strings) {
    let dark = ui.visuals().dark_mode;
    let w = ui.available_width().clamp(320.0, 500.0);
    let h = w * 0.56;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);

    let pt = |nx: f32, ny: f32| -> Pos2 {
        Pos2::new(rect.min.x + nx * rect.width(), rect.min.y + ny * rect.height())
    };
    let s = rect.width() / 480.0;

    // Theme palette
    let card_bg = if dark {
        Color32::from_rgb(24, 26, 30)
    } else {
        Color32::from_rgb(242, 244, 248)
    };
    let card_border = if dark {
        Color32::from_gray(58)
    } else {
        Color32::from_gray(200)
    };
    let shell_stroke = if dark {
        Color32::from_gray(145)
    } else {
        Color32::from_gray(95)
    };
    let pill_fill = if dark {
        Color32::from_rgb(48, 50, 56)
    } else {
        Color32::from_rgb(220, 224, 232)
    };
    let label_color = if dark {
        Color32::from_gray(225)
    } else {
        Color32::from_gray(35)
    };
    let blue_accent = if dark {
        Color32::from_rgb(100, 155, 220)
    } else {
        Color32::from_rgb(45, 115, 200)
    };
    let stick_fill = if dark {
        Color32::from_rgb(50, 68, 92)
    } else {
        Color32::from_rgb(195, 215, 240)
    };
    let dpad_fill = if dark {
        Color32::from_gray(155)
    } else {
        Color32::from_gray(105)
    };
    let callout_gray = if dark {
        Color32::from_gray(140)
    } else {
        Color32::from_gray(110)
    };

    // Card background
    painter.rect(
        rect,
        CornerRadius::same(8),
        card_bg,
        Stroke::new(1.0, card_border),
        egui::StrokeKind::Inside,
    );

    // Helper to sample cubic bezier segments into a smooth polyline
    let sample_cubic = |pts: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, steps: usize| {
        for i in 1..=steps {
            let u = i as f32 / steps as f32;
            let inv = 1.0 - u;
            let x = inv * inv * inv * p0.x
                + 3.0 * inv * inv * u * p1.x
                + 3.0 * inv * u * u * p2.x
                + u * u * u * p3.x;
            let y = inv * inv * inv * p0.y
                + 3.0 * inv * inv * u * p1.y
                + 3.0 * inv * u * u * p2.y
                + u * u * u * p3.y;
            pts.push(Pos2::new(x, y));
        }
    };

    // LT & RT trigger pills + vertical callouts
    let draw_trigger = |cx: f32, tag: &str, caption: &str| {
        let tr = egui::Rect::from_center_size(pt(cx, 0.215), Vec2::new(56.0 * s, 21.0 * s));
        painter.rect(
            tr,
            CornerRadius::same(6),
            pill_fill,
            Stroke::new(1.2, shell_stroke),
            egui::StrokeKind::Inside,
        );
        painter.text(
            tr.center(),
            egui::Align2::CENTER_CENTER,
            tag,
            egui::FontId::proportional(11.5 * s),
            label_color,
        );
        let line_top = pt(cx, 0.125);
        let line_bot = Pos2::new(tr.center().x, tr.min.y - 1.0);
        painter.line_segment([line_top, line_bot], Stroke::new(1.3, callout_gray));
        painter.text(
            pt(cx, 0.08),
            egui::Align2::CENTER_CENTER,
            caption,
            egui::FontId::proportional(13.0 * s),
            label_color,
        );
    };
    draw_trigger(0.27, "LT", t.diag_right_click);
    draw_trigger(0.73, "RT", t.diag_left_click);

    // LB & RB bumper pills
    for (cx, tag) in [(0.315, "LB"), (0.685, "RB")] {
        let br = egui::Rect::from_center_size(pt(cx, 0.30), Vec2::new(48.0 * s, 14.0 * s));
        painter.rect_filled(br, CornerRadius::same(4), pill_fill);
        painter.text(
            br.center(),
            egui::Align2::CENTER_CENTER,
            tag,
            egui::FontId::proportional(10.0 * s),
            label_color,
        );
    }

    // Smooth Xbox-style controller contour
    let mut contour = vec![pt(0.32, 0.295)];
    contour.push(pt(0.68, 0.295));
    // Right shoulder + grip outer curve
    sample_cubic(
        &mut contour,
        pt(0.68, 0.295),
        pt(0.77, 0.295),
        pt(0.81, 0.40),
        pt(0.845, 0.67),
        14,
    );
    // Right grip bottom curve
    sample_cubic(
        &mut contour,
        pt(0.845, 0.67),
        pt(0.86, 0.785),
        pt(0.765, 0.81),
        pt(0.715, 0.715),
        12,
    );
    // Bottom center arch
    contour.push(pt(0.67, 0.645));
    contour.push(pt(0.33, 0.645));
    contour.push(pt(0.285, 0.715));
    // Left grip bottom curve
    sample_cubic(
        &mut contour,
        pt(0.285, 0.715),
        pt(0.235, 0.81),
        pt(0.14, 0.785),
        pt(0.155, 0.67),
        12,
    );
    // Left grip outer curve + shoulder
    sample_cubic(
        &mut contour,
        pt(0.155, 0.67),
        pt(0.19, 0.40),
        pt(0.23, 0.295),
        pt(0.32, 0.295),
        14,
    );
    painter.add(egui::Shape::closed_line(
        contour,
        Stroke::new(1.8 * s, shell_stroke),
    ));

    // Guide (X) button
    let guide_c = pt(0.50, 0.345);
    painter.circle(
        guide_c,
        12.5 * s,
        pill_fill,
        Stroke::new(1.2, shell_stroke),
    );
    painter.text(
        guide_c,
        egui::Align2::CENTER_CENTER,
        "X",
        egui::FontId::proportional(11.5 * s),
        label_color,
    );

    // View & Menu small pills
    for cx in [0.45, 0.55] {
        let r = egui::Rect::from_center_size(pt(cx, 0.415), Vec2::new(18.0 * s, 8.5 * s));
        painter.rect_filled(r, CornerRadius::same(4), callout_gray);
    }

    // Left Stick + blue L-shaped callout to Scroll
    let ls_c = pt(0.325, 0.45);
    let stick_r = 24.0 * s;
    painter.circle(ls_c, stick_r, stick_fill, Stroke::new(2.0 * s, blue_accent));
    painter.circle_stroke(ls_c, 13.5 * s, Stroke::new(1.3 * s, blue_accent));
    let ls_top = Pos2::new(ls_c.x, ls_c.y - stick_r);
    let ls_elbow = Pos2::new(ls_c.x, ls_top.y - 7.0 * s);
    let ls_left = Pos2::new(pt(0.08, 0.0).x, ls_elbow.y);
    painter.line_segment([ls_top, ls_elbow], Stroke::new(1.4 * s, blue_accent));
    painter.line_segment([ls_elbow, ls_left], Stroke::new(1.4 * s, blue_accent));
    painter.text(
        Pos2::new(ls_left.x, ls_left.y - 4.0 * s),
        egui::Align2::LEFT_BOTTOM,
        t.diag_scroll,
        egui::FontId::proportional(12.5 * s),
        blue_accent,
    );

    // D-Pad (+) + angled gray callout to Arrow Keys
    let dp_c = pt(0.405, 0.575);
    let dp_h = egui::Rect::from_center_size(dp_c, Vec2::new(30.0 * s, 10.5 * s));
    let dp_v = egui::Rect::from_center_size(dp_c, Vec2::new(10.5 * s, 30.0 * s));
    painter.rect_filled(dp_h, CornerRadius::same(2), dpad_fill);
    painter.rect_filled(dp_v, CornerRadius::same(2), dpad_fill);
    let dp_start = Pos2::new(dp_c.x - 2.0 * s, dp_v.max.y);
    let dp_knee = pt(0.33, 0.835);
    let dp_end = pt(0.08, 0.835);
    painter.line_segment([dp_start, dp_knee], Stroke::new(1.2 * s, callout_gray));
    painter.line_segment([dp_knee, dp_end], Stroke::new(1.2 * s, callout_gray));
    painter.text(
        Pos2::new(dp_end.x, dp_end.y + 5.0 * s),
        egui::Align2::LEFT_TOP,
        t.diag_dpad,
        egui::FontId::proportional(12.5 * s),
        label_color,
    );

    // Right Stick + blue L-shaped callout to Mouse Move
    let rs_c = pt(0.585, 0.575);
    painter.circle(rs_c, stick_r, stick_fill, Stroke::new(2.0 * s, blue_accent));
    painter.circle_stroke(rs_c, 13.5 * s, Stroke::new(1.3 * s, blue_accent));
    let rs_bot = Pos2::new(rs_c.x, rs_c.y + stick_r);
    let rs_elbow = Pos2::new(rs_c.x, pt(0.0, 0.885).y);
    let rs_right = Pos2::new(pt(0.71, 0.0).x, rs_elbow.y);
    painter.line_segment([rs_bot, rs_elbow], Stroke::new(1.4 * s, blue_accent));
    painter.line_segment([rs_elbow, rs_right], Stroke::new(1.4 * s, blue_accent));
    painter.text(
        Pos2::new(rs_right.x + 6.0 * s, rs_right.y),
        egui::Align2::LEFT_CENTER,
        t.diag_mouse_move,
        egui::FontId::proportional(12.5 * s),
        blue_accent,
    );

    // Face Buttons diamond (Y, X, B, A)
    let fc = pt(0.705, 0.45);
    let f_off = 20.0 * s;
    let f_r = 10.5 * s;
    let col_a = Color32::from_rgb(85, 190, 125);
    let col_b = Color32::from_rgb(225, 95, 100);
    let col_x = Color32::from_rgb(90, 165, 240);
    let col_y = Color32::from_rgb(225, 180, 65);

    for (dx, dy, ch, col) in [
        (0.0, -f_off, "Y", col_y),
        (-f_off, 0.0, "X", col_x),
        (f_off, 0.0, "B", col_b),
        (0.0, f_off, "A", col_a),
    ] {
        let c = Pos2::new(fc.x + dx, fc.y + dy);
        let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38);
        painter.circle(c, f_r, fill, Stroke::new(1.4 * s, col));
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            ch,
            egui::FontId::proportional(11.0 * s),
            col,
        );
    }

    // Bottom 2x2 face-button legend + compact extra keys hint
    ui.add_space(6.0);
    egui::Grid::new("onboarding_diagram_legend")
        .num_columns(2)
        .spacing([28.0, 4.0])
        .show(ui, |ui| {
            let draw_badge = |ui: &mut egui::Ui, ch: &str, col: Color32, text: &str| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    let p = ui.painter_at(r);
                    let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 40);
                    p.circle_filled(r.center(), 8.5, fill);
                    p.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        ch,
                        egui::FontId::proportional(11.0),
                        col,
                    );
                    ui.label(RichText::new(text).small());
                });
            };

            draw_badge(ui, "A", col_a, "Enter");
            draw_badge(ui, "B", col_b, "Esc");
            ui.end_row();
            draw_badge(ui, "X", col_x, "Backspace");
            draw_badge(ui, "Y", col_y, "Space");
            ui.end_row();
        });

    ui.add_space(4.0);
    ui.label(RichText::new(t.diag_extra_footer).small().weak());
}

/// Draws a leader line with a filled triangular arrowhead from `start` to `end`.
fn draw_guide_arrow(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let delta = end - start;
    let len = delta.length();
    if len < 2.0 {
        return;
    }
    let dir = delta / len;
    let perp = Vec2::new(-dir.y, dir.x);

    let head_len = 10.0_f32.min(len * 0.45);
    let head_half_w = 5.5;
    let shaft_end = end - dir * (head_len * 0.75);

    // Origin dot on callout edge
    painter.circle_filled(start, 3.0, color);
    // Leader line shaft
    painter.line_segment([start, shaft_end], Stroke::new(2.0, color));
    // Filled arrowhead
    let left = end - dir * head_len + perp * head_half_w;
    let right = end - dir * head_len - perp * head_half_w;
    painter.add(egui::Shape::convex_polygon(
        vec![end, left, right],
        color,
        Stroke::NONE,
    ));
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
        ui.label(RichText::new("—").weak());
    } else {
        match parse_action(current) {
            Ok(_) => {
                ui.label(RichText::new("✓").color(Color32::from_rgb(65, 195, 115)));
            }
            Err(err) => {
                ui.label(RichText::new("✗").color(Color32::from_rgb(235, 80, 80)))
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

    fn label(self, t: &'static Strings) -> &'static str {
        match self {
            Self::None => t.mode_none,
            Self::Keys => t.mode_keys,
            Self::Mouse => t.mode_mouse,
            Self::Scroll => t.mode_scroll,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_stick_editor(
    ui: &mut egui::Ui,
    locale: Locale,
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
    let t = locale.text();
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
                    ui.label(t.label_mode);
                    let mut mode = StickModeChoice::from_config(stick);
                    let prev_mode = mode;
                    egui::ComboBox::from_id_salt(format!("{id_prefix}_mode"))
                        .selected_text(mode.label(t))
                        .show_ui(ui, |ui| {
                            for choice in [
                                StickModeChoice::Keys,
                                StickModeChoice::Mouse,
                                StickModeChoice::Scroll,
                                StickModeChoice::None,
                            ] {
                                ui.selectable_value(&mut mode, choice, choice.label(t));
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
                    ui.label(RichText::new(t.stick_disabled_hint).weak());
                }
                StickConfig::Keys {
                    deadzone,
                    up,
                    down,
                    left,
                    right,
                } => {
                    render_optional_deadzone(ui, locale, deadzone, default_dz);
                    ui.add_space(4.0);
                    egui::Grid::new(format!("{id_prefix}_keys_grid"))
                        .num_columns(4)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            render_direction_input(
                                ui,
                                t,
                                t.dir_up,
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
                                t,
                                t.dir_down,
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
                                t,
                                t.dir_left,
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
                                t,
                                t.dir_right,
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
                    render_optional_deadzone(ui, locale, deadzone, default_dz);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(t.label_sensitivity);
                        ui.add(
                            egui::Slider::new(sensitivity, 100.0..=3000.0)
                                .suffix(" px/s")
                                .fixed_decimals(0),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(t.label_curve);
                        ui.add(egui::Slider::new(curve, 1.0..=3.0).fixed_decimals(2));
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(invert_x, t.checkbox_invert_x);
                        ui.checkbox(invert_y, t.checkbox_invert_y);
                    });
                }
                StickConfig::Scroll {
                    deadzone,
                    speed,
                    invert_x,
                    invert_y,
                } => {
                    render_optional_deadzone(ui, locale, deadzone, default_dz);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(t.label_scroll_speed);
                        ui.add(
                            egui::Slider::new(speed, 1.0..=60.0)
                                .suffix(" /s")
                                .fixed_decimals(1),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(invert_x, t.checkbox_invert_h);
                        ui.checkbox(invert_y, t.checkbox_invert_v);
                    });
                }
            }
        });
}

fn render_optional_deadzone(
    ui: &mut egui::Ui,
    locale: Locale,
    deadzone: &mut Option<f32>,
    default_dz: f32,
) {
    let t = locale.text();
    let mut custom = deadzone.is_some();
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut custom, t.checkbox_custom_deadzone)
            .changed()
        {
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
                RichText::new(t.using_global_deadzone(locale, default_dz))
                    .small()
                    .weak(),
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_direction_input(
    ui: &mut egui::Ui,
    t: &'static Strings,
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
        let btn = egui::Button::new(
            RichText::new(t.capture_prompt_short)
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(Color32::from_rgb(35, 95, 165))
        .stroke(Stroke::new(1.5, Color32::from_rgb(110, 195, 255)));
        ui.add_sized([155.0, 24.0], btn);
    } else if is_this_manual {
        let mut text = current.clone();
        let resp = ui.add_sized(
            [155.0, 24.0],
            egui::TextEdit::singleline(&mut text).hint_text(t.manual_input_hint),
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
            RichText::new(t.click_to_bind_short).weak()
        } else {
            RichText::new(&current).monospace()
        };
        let btn = egui::Button::new(display)
            .fill(ui.visuals().extreme_bg_color)
            .stroke(ui.visuals().widgets.inactive.bg_stroke);
        if ui
            .add_sized([155.0, 24.0], btn)
            .on_hover_text(t.click_to_bind_tooltip)
            .clicked()
        {
            *pending_start_capture = Some(target.clone());
        }
    }

    if is_this_capturing {
        let resp = ui.button(t.btn_cancel);
        *cancel_rect = Some(resp.rect);
        if resp.clicked() {
            *pending_cancel_capture = true;
        }
    } else if ui
        .button(if is_this_manual { t.btn_done } else { "✎" })
        .on_hover_text(t.tooltip_manual_edit)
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
    let dark = ui.visuals().dark_mode;

    let bg = if dark {
        Color32::from_gray(28)
    } else {
        Color32::from_gray(235)
    };
    let ring = if dark {
        Color32::from_gray(95)
    } else {
        Color32::from_gray(155)
    };
    let cross = if dark {
        Color32::from_gray(50)
    } else {
        Color32::from_gray(205)
    };

    painter.circle_filled(center, radius, bg);
    painter.circle_stroke(center, radius, Stroke::new(1.5, ring));

    painter.line_segment(
        [
            Pos2::new(center.x - radius, center.y),
            Pos2::new(center.x + radius, center.y),
        ],
        Stroke::new(1.0, cross),
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - radius),
            Pos2::new(center.x, center.y + radius),
        ],
        Stroke::new(1.0, cross),
    );

    let dz_r = radius * deadzone.clamp(0.0, 0.99);
    painter.circle_stroke(
        center,
        dz_r,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(235, 165, 50, 160)),
    );

    let mag = (pos.0 * pos.0 + pos.1 * pos.1).sqrt();
    let clamped_x = pos.0.clamp(-1.0, 1.0);
    let clamped_y = pos.1.clamp(-1.0, 1.0);
    let dot = Pos2::new(center.x + clamped_x * radius, center.y - clamped_y * radius);
    let dot_color = if mag > deadzone {
        Color32::from_rgb(55, 185, 240)
    } else if dark {
        Color32::from_gray(165)
    } else {
        Color32::from_gray(100)
    };
    painter.circle_filled(dot, 5.0, dot_color);
}
