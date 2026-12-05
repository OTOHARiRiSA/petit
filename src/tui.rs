use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event as TermEvent, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Cell, Gauge, List, ListItem, Paragraph, Row, Table, TableState, Tabs, Wrap,
};
use ratatui::{Frame, Terminal};

use crate::config::{
    AppConfig, BUTTON_SPECS, BuiltinProfile, Config, RawConfig, StickConfig, SwitchRule,
    ThemePreference, parse_action,
};
use crate::engine::{EngineStatus, MapperEngine};
use crate::i18n::{Locale, Strings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TuiTab {
    Buttons,
    Sticks,
    General,
    FastSwitch,
    Preferences,
    About,
}

impl TuiTab {
    const ALL: [TuiTab; 6] = [
        TuiTab::Buttons,
        TuiTab::Sticks,
        TuiTab::General,
        TuiTab::FastSwitch,
        TuiTab::Preferences,
        TuiTab::About,
    ];

    fn index(self) -> usize {
        match self {
            TuiTab::Buttons => 0,
            TuiTab::Sticks => 1,
            TuiTab::General => 2,
            TuiTab::FastSwitch => 3,
            TuiTab::Preferences => 4,
            TuiTab::About => 5,
        }
    }

    fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EditMode {
    None,
    ButtonAction { button_key: String, buffer: String },
    KeymapPath { buffer: String },
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Terminal<CrosstermBackend<Stdout>>, String> {
        enable_raw_mode().map_err(|e| format!("Failed to enable raw mode: {e}"))?;
        let mut stdout = io::stdout();
        if let Err(e) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(format!("Failed to enter alternate screen: {e}"));
        }
        let backend = CrosstermBackend::new(stdout);
        Terminal::new(backend).map_err(|e| {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
            format!("Failed to initialize terminal: {e}")
        })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

struct TuiApp {
    app_config_path: PathBuf,
    app_config: AppConfig,
    keymap_path: PathBuf,
    raw: RawConfig,
    saved_raw: RawConfig,
    engine: MapperEngine,
    tab: TuiTab,
    button_index: usize,
    stick_side_right: bool,
    rule_index: usize,
    pref_index: usize,
    edit: EditMode,
    notice: Option<(bool, String)>, // (is_error, message)
    should_quit: bool,
}

impl TuiApp {
    fn locale(&self) -> Locale {
        self.app_config.language
    }

    fn t(&self) -> &'static Strings {
        self.app_config.language.text()
    }

    fn is_dirty(&self) -> bool {
        self.raw != self.saved_raw
    }

    fn save_app_config(&mut self) {
        if let Err(e) = self.app_config.save_to_file(&self.app_config_path) {
            let loc = self.locale();
            self.notice = Some((true, loc.text().notice_save_error(loc, &e.to_string())));
        }
    }

    fn apply_config(&mut self, also_save: bool) {
        let loc = self.locale();
        let t = loc.text();

        let validated = match Config::try_from_raw(self.raw.clone()) {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some((true, t.notice_validation_error(loc, &e.to_string())));
                return;
            }
        };

        if also_save {
            if let Err(e) = self.raw.save_to_file(&self.keymap_path) {
                self.notice = Some((true, t.notice_save_error(loc, &e.to_string())));
                return;
            }
            self.saved_raw = self.raw.clone();
            self.engine.reload_config(validated);
            if self.app_config.remember_keymap_path {
                self.app_config.last_keymap_path =
                    Some(self.keymap_path.to_string_lossy().to_string());
                self.save_app_config();
            }
            self.notice = Some((
                false,
                t.notice_saved_applied(loc, &self.keymap_path.display().to_string()),
            ));
        } else {
            self.engine.reload_config(validated);
            self.notice = Some((false, t.notice_apply_only.to_string()));
        }
    }

    fn reload_keymap(&mut self) {
        let loc = self.locale();
        let t = loc.text();
        match RawConfig::from_file(&self.keymap_path) {
            Ok(loaded) => match Config::try_from_raw(loaded.clone()) {
                Ok(validated) => {
                    self.raw = loaded.clone();
                    self.saved_raw = loaded;
                    self.engine.reload_config(validated);
                    if self.app_config.remember_keymap_path {
                        self.app_config.last_keymap_path =
                            Some(self.keymap_path.to_string_lossy().to_string());
                        self.save_app_config();
                    }
                    self.notice = Some((
                        false,
                        t.notice_reloaded(loc, &self.keymap_path.display().to_string()),
                    ));
                }
                Err(e) => {
                    self.notice = Some((true, t.notice_validation_error(loc, &e.to_string())));
                }
            },
            Err(e) => {
                self.notice = Some((true, t.notice_load_error(loc, &e.to_string())));
            }
        }
    }

    fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers, status: &EngineStatus) {
        // Ctrl+C always quits cleanly
        if code == KeyCode::Char('c') && modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }

        // Handle inline text editing mode first
        if !matches!(self.edit, EditMode::None) {
            match code {
                KeyCode::Esc => {
                    self.edit = EditMode::None;
                }
                KeyCode::Enter => {
                    let mode = std::mem::replace(&mut self.edit, EditMode::None);
                    match mode {
                        EditMode::ButtonAction { button_key, buffer } => {
                            let trimmed = buffer.trim();
                            if trimmed.is_empty() {
                                self.raw.buttons.remove(&button_key);
                            } else {
                                self.raw.buttons.insert(button_key, trimmed.to_string());
                            }
                        }
                        EditMode::KeymapPath { buffer } => {
                            let trimmed = buffer.trim();
                            if !trimmed.is_empty() {
                                self.keymap_path = PathBuf::from(trimmed);
                                if self.app_config.remember_keymap_path {
                                    self.app_config.last_keymap_path = Some(trimmed.to_string());
                                    self.save_app_config();
                                }
                            }
                        }
                        EditMode::None => {}
                    }
                }
                KeyCode::Backspace => match &mut self.edit {
                    EditMode::ButtonAction { buffer, .. } | EditMode::KeymapPath { buffer } => {
                        buffer.pop();
                    }
                    EditMode::None => {}
                },
                KeyCode::Char(ch) => match &mut self.edit {
                    EditMode::ButtonAction { buffer, .. } | EditMode::KeymapPath { buffer } => {
                        buffer.push(ch);
                    }
                    EditMode::None => {}
                },
                _ => {}
            }
            return;
        }

        // Global shortcuts
        match code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                return;
            }
            KeyCode::Tab => {
                self.tab = self.tab.next();
                return;
            }
            KeyCode::BackTab => {
                self.tab = self.tab.prev();
                return;
            }
            KeyCode::Char('1') => {
                self.tab = TuiTab::Buttons;
                return;
            }
            KeyCode::Char('2') => {
                self.tab = TuiTab::Sticks;
                return;
            }
            KeyCode::Char('3') => {
                self.tab = TuiTab::General;
                return;
            }
            KeyCode::Char('4') => {
                self.tab = TuiTab::FastSwitch;
                return;
            }
            KeyCode::Char('5') => {
                self.tab = TuiTab::Preferences;
                return;
            }
            KeyCode::Char('6') => {
                self.tab = TuiTab::About;
                return;
            }
            KeyCode::Char(' ') => {
                self.engine.set_enabled(!status.enabled);
                return;
            }
            KeyCode::Char('a') => {
                self.apply_config(false);
                return;
            }
            KeyCode::Char('s') => {
                self.apply_config(true);
                return;
            }
            KeyCode::Char('r') => {
                self.reload_keymap();
                return;
            }
            _ => {}
        }

        // Tab-specific controls
        match self.tab {
            TuiTab::Buttons => match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.button_index > 0 {
                        self.button_index -= 1;
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.button_index + 1 < BUTTON_SPECS.len() {
                        self.button_index += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char('e') => {
                    let key = BUTTON_SPECS[self.button_index].0.to_string();
                    let cur = self.raw.buttons.get(&key).cloned().unwrap_or_default();
                    self.edit = EditMode::ButtonAction {
                        button_key: key,
                        buffer: cur,
                    };
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    let key = BUTTON_SPECS[self.button_index].0;
                    self.raw.buttons.remove(key);
                }
                _ => {}
            },
            TuiTab::Sticks => match code {
                KeyCode::Left | KeyCode::Char('h') => self.stick_side_right = false,
                KeyCode::Right | KeyCode::Char('l') => self.stick_side_right = true,
                KeyCode::Char('m') => {
                    let stick = if self.stick_side_right {
                        &mut self.raw.right_stick
                    } else {
                        &mut self.raw.left_stick
                    };
                    *stick = match stick {
                        StickConfig::Keys { .. } => StickConfig::Mouse {
                            deadzone: Some(0.12),
                            sensitivity: 900.0,
                            curve: 1.6,
                            invert_x: false,
                            invert_y: false,
                        },
                        StickConfig::Mouse { .. } => StickConfig::Scroll {
                            deadzone: Some(0.20),
                            speed: 14.0,
                            invert_x: false,
                            invert_y: false,
                        },
                        StickConfig::Scroll { .. } => StickConfig::None,
                        StickConfig::None => StickConfig::Keys {
                            deadzone: Some(0.20),
                            up: Some("key:w".to_string()),
                            down: Some("key:s".to_string()),
                            left: Some("key:a".to_string()),
                            right: Some("key:d".to_string()),
                        },
                    };
                }
                KeyCode::Char('+') | KeyCode::Char('=') => {
                    let stick = if self.stick_side_right {
                        &mut self.raw.right_stick
                    } else {
                        &mut self.raw.left_stick
                    };
                    match stick {
                        StickConfig::Mouse { sensitivity, .. } => {
                            *sensitivity = (*sensitivity + 50.0).min(3000.0);
                        }
                        StickConfig::Scroll { speed, .. } => {
                            *speed = (*speed + 2.0).min(60.0);
                        }
                        StickConfig::Keys { deadzone, .. } => {
                            let dz = deadzone.unwrap_or(self.raw.general.deadzone);
                            *deadzone = Some((dz + 0.02).min(0.5));
                        }
                        StickConfig::None => {}
                    }
                }
                KeyCode::Char('-') => {
                    let stick = if self.stick_side_right {
                        &mut self.raw.right_stick
                    } else {
                        &mut self.raw.left_stick
                    };
                    match stick {
                        StickConfig::Mouse { sensitivity, .. } => {
                            *sensitivity = (*sensitivity - 50.0).max(100.0);
                        }
                        StickConfig::Scroll { speed, .. } => {
                            *speed = (*speed - 2.0).max(1.0);
                        }
                        StickConfig::Keys { deadzone, .. } => {
                            let dz = deadzone.unwrap_or(self.raw.general.deadzone);
                            *deadzone = Some((dz - 0.02).max(0.0));
                        }
                        StickConfig::None => {}
                    }
                }
                KeyCode::Char('i') => {
                    let stick = if self.stick_side_right {
                        &mut self.raw.right_stick
                    } else {
                        &mut self.raw.left_stick
                    };
                    match stick {
                        StickConfig::Mouse { invert_y, .. }
                        | StickConfig::Scroll { invert_y, .. } => {
                            *invert_y = !*invert_y;
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            TuiTab::General => match code {
                KeyCode::Char('+') | KeyCode::Char('=') => {
                    self.raw.general.poll_rate_hz = (self.raw.general.poll_rate_hz + 10).min(500);
                }
                KeyCode::Char('-') => {
                    self.raw.general.poll_rate_hz =
                        self.raw.general.poll_rate_hz.saturating_sub(10).max(30);
                }
                _ => {}
            },
            TuiTab::FastSwitch => match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.rule_index > 0 {
                        self.rule_index -= 1;
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.rule_index + 1 < self.app_config.switch_rules.len() {
                        self.rule_index += 1;
                    }
                }
                KeyCode::Char('t') => {
                    self.app_config.auto_switch_enabled = !self.app_config.auto_switch_enabled;
                    self.save_app_config();
                    self.engine.update_switch_rules(
                        self.app_config.auto_switch_enabled,
                        self.app_config.switch_rules.clone(),
                    );
                }
                KeyCode::Enter => {
                    if let Some(rule) = self.app_config.switch_rules.get_mut(self.rule_index) {
                        rule.enabled = !rule.enabled;
                        self.save_app_config();
                        self.engine.update_switch_rules(
                            self.app_config.auto_switch_enabled,
                            self.app_config.switch_rules.clone(),
                        );
                    }
                }
                KeyCode::Char('n') => {
                    let rule = if let Some(ref ext) = status.last_external_app {
                        let stem = ext
                            .process_name
                            .strip_suffix(".exe")
                            .or_else(|| ext.process_name.strip_suffix(".EXE"))
                            .unwrap_or(&ext.process_name);
                        SwitchRule {
                            name: stem.to_string(),
                            process: ext.process_name.clone(),
                            title_contains: String::new(),
                            config_path: BuiltinProfile::Disabled.token().to_string(),
                            enabled: true,
                        }
                    } else {
                        SwitchRule {
                            name: "Game".to_string(),
                            process: "game.exe".to_string(),
                            title_contains: String::new(),
                            config_path: BuiltinProfile::Disabled.token().to_string(),
                            enabled: true,
                        }
                    };
                    self.app_config.switch_rules.push(rule);
                    self.rule_index = self.app_config.switch_rules.len().saturating_sub(1);
                    self.save_app_config();
                    self.engine.update_switch_rules(
                        self.app_config.auto_switch_enabled,
                        self.app_config.switch_rules.clone(),
                    );
                }
                KeyCode::Char('p') => {
                    if let Some(rule) = self.app_config.switch_rules.get_mut(self.rule_index) {
                        let next = match BuiltinProfile::parse_token(&rule.config_path) {
                            Some(BuiltinProfile::Disabled) => BuiltinProfile::Desktop,
                            Some(BuiltinProfile::Desktop) => BuiltinProfile::Navigation,
                            Some(BuiltinProfile::Navigation) | None => BuiltinProfile::Disabled,
                        };
                        rule.config_path = next.token().to_string();
                        self.save_app_config();
                        self.engine.update_switch_rules(
                            self.app_config.auto_switch_enabled,
                            self.app_config.switch_rules.clone(),
                        );
                    }
                }
                KeyCode::Char('d') | KeyCode::Delete => {
                    if self.rule_index < self.app_config.switch_rules.len() {
                        self.app_config.switch_rules.remove(self.rule_index);
                        if self.rule_index > 0
                            && self.rule_index >= self.app_config.switch_rules.len()
                        {
                            self.rule_index -= 1;
                        }
                        self.save_app_config();
                        self.engine.update_switch_rules(
                            self.app_config.auto_switch_enabled,
                            self.app_config.switch_rules.clone(),
                        );
                    }
                }
                _ => {}
            },
            TuiTab::Preferences => match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.pref_index > 0 {
                        self.pref_index -= 1;
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.pref_index < 5 {
                        self.pref_index += 1;
                    }
                }
                KeyCode::Enter => match self.pref_index {
                    0 => {
                        self.app_config.language = match self.app_config.language {
                            Locale::ZhCn => Locale::JaJp,
                            Locale::JaJp => Locale::EnUs,
                            Locale::EnUs => Locale::ZhCn,
                        };
                        self.save_app_config();
                    }
                    1 => {
                        self.app_config.theme = match self.app_config.theme {
                            ThemePreference::Dark => ThemePreference::Light,
                            ThemePreference::Light => ThemePreference::Dark,
                        };
                        self.save_app_config();
                    }
                    2 => {
                        self.app_config.auto_start_mapping = !self.app_config.auto_start_mapping;
                        self.save_app_config();
                    }
                    3 => {
                        self.app_config.side_wheel_scroll = !self.app_config.side_wheel_scroll;
                        self.save_app_config();
                    }
                    4 => {
                        self.app_config.remember_keymap_path =
                            !self.app_config.remember_keymap_path;
                        if self.app_config.remember_keymap_path {
                            self.app_config.last_keymap_path =
                                Some(self.keymap_path.to_string_lossy().to_string());
                        } else {
                            self.app_config.last_keymap_path = None;
                        }
                        self.save_app_config();
                    }
                    5 => {
                        self.edit = EditMode::KeymapPath {
                            buffer: self.keymap_path.to_string_lossy().to_string(),
                        };
                    }
                    _ => {}
                },
                _ => {}
            },
            TuiTab::About => {}
        }
    }

    fn render(&self, f: &mut Frame, status: &EngineStatus) {
        let t = self.t();
        let loc = self.locale();

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header
                Constraint::Length(3), // Tabs
                Constraint::Min(10),   // Main body
                Constraint::Length(3), // Footer / status
            ])
            .split(f.area());

        // Header
        let (status_badge, status_color) = if status.error.is_some() {
            (t.status_error, Color::Red)
        } else if status.enabled {
            (t.status_running, Color::Green)
        } else {
            (t.status_paused, Color::Yellow)
        };
        let connected = status.gamepads.iter().filter(|g| g.connected).count();
        let gp_str = if connected > 0 {
            t.connected_gamepads(loc, connected)
        } else {
            t.no_gamepad.to_string()
        };
        let dirty_mark = if self.is_dirty() { " *" } else { "" };

        let header = Paragraph::new(Line::from(vec![
            Span::styled(
                " petit ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("│ "),
            Span::styled(
                format!("● {status_badge}"),
                Style::default()
                    .fg(status_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("  │  {gp_str}  │  ")),
            Span::styled(
                format!("{}{dirty_mark}", self.keymap_path.display()),
                Style::default().fg(Color::Gray),
            ),
        ]))
        .block(Block::default().borders(Borders::ALL));
        f.render_widget(header, chunks[0]);

        // Tabs
        let tab_titles: Vec<Line> = [
            format!("1 {}", t.tab_buttons),
            format!("2 {}", t.tab_sticks),
            format!("3 {}", t.tab_general),
            format!("4 {}", t.tab_fast_switch),
            format!("5 {}", t.tab_preferences),
            format!("6 {}", t.tab_about),
        ]
        .into_iter()
        .map(Line::from)
        .collect();

        let tabs = Tabs::new(tab_titles)
            .select(self.tab.index())
            .block(Block::default().borders(Borders::ALL))
            .highlight_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            );
        f.render_widget(tabs, chunks[1]);

        // Body
        match self.tab {
            TuiTab::Buttons => self.render_buttons_tab(f, chunks[2], status),
            TuiTab::Sticks => self.render_sticks_tab(f, chunks[2], status),
            TuiTab::General => self.render_general_tab(f, chunks[2], status),
            TuiTab::FastSwitch => self.render_fast_switch_tab(f, chunks[2], status),
            TuiTab::Preferences => self.render_preferences_tab(f, chunks[2]),
            TuiTab::About => self.render_about_tab(f, chunks[2]),
        }

        // Footer
        let footer_line = if let Some(err) = &status.error {
            Line::from(Span::styled(
                format!(" ⚠ {err}"),
                Style::default().fg(Color::Red),
            ))
        } else if let EditMode::ButtonAction { buffer, .. } | EditMode::KeymapPath { buffer } =
            &self.edit
        {
            Line::from(vec![
                Span::styled(
                    " EDIT: ",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("{buffer}▏  (Enter: OK, Esc: Cancel)")),
            ])
        } else if let Some((is_err, msg)) = &self.notice {
            let color = if *is_err { Color::Red } else { Color::Green };
            Line::from(Span::styled(format!(" {msg}"), Style::default().fg(color)))
        } else {
            Line::from(Span::styled(
                " Tab/1-5: Switch  │  Space: Pause/Start  │  a: Apply  │  s: Save & Apply  │  r: Reload  │  q: Quit",
                Style::default().fg(Color::DarkGray),
            ))
        };

        let footer = Paragraph::new(footer_line).block(Block::default().borders(Borders::ALL));
        f.render_widget(footer, chunks[3]);
    }

    fn render_buttons_tab(&self, f: &mut Frame, area: Rect, status: &EngineStatus) {
        let t = self.t();
        let rows: Vec<Row> = BUTTON_SPECS
            .iter()
            .enumerate()
            .map(|(idx, &(key, label, group))| {
                let pressed = status.pressed_buttons.iter().any(|b| b == key);
                let dot = if pressed {
                    Cell::from("●").style(Style::default().fg(Color::Cyan))
                } else {
                    Cell::from("○").style(Style::default().fg(Color::DarkGray))
                };

                let action_str = match &self.edit {
                    EditMode::ButtonAction { button_key, buffer } if button_key == key => {
                        format!("{buffer}▏")
                    }
                    _ => self.raw.buttons.get(key).cloned().unwrap_or_default(),
                };

                let valid_cell = if action_str.trim().is_empty() {
                    Cell::from("—").style(Style::default().fg(Color::DarkGray))
                } else if matches!(&self.edit, EditMode::ButtonAction { button_key, .. } if button_key == key)
                {
                    Cell::from("✎").style(Style::default().fg(Color::Yellow))
                } else if parse_action(&action_str).is_ok() {
                    Cell::from("✓").style(Style::default().fg(Color::Green))
                } else {
                    Cell::from("✗").style(Style::default().fg(Color::Red))
                };

                let style = if idx == self.button_index {
                    Style::default()
                        .bg(Color::DarkGray)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };

                Row::new(vec![
                    dot,
                    Cell::from(group),
                    Cell::from(label),
                    Cell::from(if action_str.is_empty() {
                        "—".to_string()
                    } else {
                        action_str
                    }),
                    valid_cell,
                ])
                .style(style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(3),
                Constraint::Length(14),
                Constraint::Length(26),
                Constraint::Min(22),
                Constraint::Length(4),
            ],
        )
        .header(
            Row::new(vec!["", "Group", "Button", "Action (Enter: Edit, Del: Clear)", ""])
                .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        )
        .block(
            Block::default()
                .title(format!(" {} ", t.tab_buttons))
                .borders(Borders::ALL),
        );

        let mut state = TableState::default();
        state.select(Some(self.button_index));
        f.render_stateful_widget(table, area, &mut state);
    }

    fn render_sticks_tab(&self, f: &mut Frame, area: Rect, status: &EngineStatus) {
        let t = self.t();
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        render_stick_panel(
            f,
            cols[0],
            t,
            t.left_stick_title,
            &self.raw.left_stick,
            self.raw.general.deadzone,
            status.left_stick,
            !self.stick_side_right,
        );
        render_stick_panel(
            f,
            cols[1],
            t,
            t.right_stick_title,
            &self.raw.right_stick,
            self.raw.general.deadzone,
            status.right_stick,
            self.stick_side_right,
        );
    }

    fn render_general_tab(&self, f: &mut Frame, area: Rect, status: &EngineStatus) {
        let t = self.t();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(9), Constraint::Min(6)])
            .split(area);

        let top_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[0]);

        let info_lines = vec![
            Line::from(format!(
                "{} {} Hz  (+/-)",
                t.label_poll_rate, self.raw.general.poll_rate_hz
            )),
            Line::from(format!(
                "{} {:.2}",
                t.label_default_deadzone, self.raw.general.deadzone
            )),
            Line::from(format!(
                "{} {:.2}",
                t.label_trigger_threshold, self.raw.triggers.threshold
            )),
            Line::from(format!(
                "{} {}",
                t.label_log_events, self.raw.general.log_events
            )),
        ];
        let settings_box = Paragraph::new(info_lines)
            .block(
                Block::default()
                    .title(format!(" {} ", t.tab_general))
                    .borders(Borders::ALL),
            )
            .wrap(Wrap { trim: true });
        f.render_widget(settings_box, top_cols[0]);

        let gp_items: Vec<ListItem> = if status.gamepads.is_empty() {
            vec![ListItem::new(Span::styled(
                t.no_gamepads_detected,
                Style::default().fg(Color::DarkGray),
            ))]
        } else {
            status
                .gamepads
                .iter()
                .map(|gp| {
                    let badge = if gp.connected {
                        t.badge_connected
                    } else {
                        t.badge_disconnected
                    };
                    ListItem::new(format!("[#{}] {} ({badge})", gp.index, gp.name))
                })
                .collect()
        };
        let gp_list = List::new(gp_items).block(
            Block::default()
                .title(format!(" {} ", t.section_detected_gamepads))
                .borders(Borders::ALL),
        );
        f.render_widget(gp_list, top_cols[1]);

        let ev_items: Vec<ListItem> = if status.recent_events.is_empty() {
            vec![ListItem::new(Span::styled(
                t.no_events_yet,
                Style::default().fg(Color::DarkGray),
            ))]
        } else {
            status
                .recent_events
                .iter()
                .rev()
                .take(15)
                .map(|s| ListItem::new(s.as_str()))
                .collect()
        };
        let ev_list = List::new(ev_items).block(
            Block::default()
                .title(format!(" {} ", t.section_live_events))
                .borders(Borders::ALL),
        );
        f.render_widget(ev_list, rows[1]);
    }

    fn render_fast_switch_tab(&self, f: &mut Frame, area: Rect, status: &EngineStatus) {
        let t = self.t();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(6), Constraint::Min(6)])
            .split(area);

        let check = if self.app_config.auto_switch_enabled {
            "[x]"
        } else {
            "[ ]"
        };
        let active_str = status
            .active_switch_profile
            .as_deref()
            .unwrap_or(t.fs_default_profile);
        let last_app_str = match &status.last_external_app {
            Some(ext) if !ext.window_title.is_empty() => {
                format!("{} — {}", ext.process_name, ext.window_title)
            }
            Some(ext) => ext.process_name.clone(),
            None => t.fs_no_app_yet.to_string(),
        };

        let header_box = Paragraph::new(vec![
            Line::from(format!("{check} {}  (t: Toggle)", t.fs_enable)),
            Line::from(format!("{} {active_str}", t.fs_active_profile)),
            Line::from(format!("{} {last_app_str}", t.fs_last_app)),
        ])
        .block(
            Block::default()
                .title(format!(" {} ", t.fs_title))
                .borders(Borders::ALL),
        )
        .wrap(Wrap { trim: true });
        f.render_widget(header_box, rows[0]);

        let items: Vec<ListItem> = if self.app_config.switch_rules.is_empty() {
            vec![ListItem::new(Span::styled(
                t.fs_empty_rules,
                Style::default().fg(Color::DarkGray),
            ))]
        } else {
            self.app_config
                .switch_rules
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let en = if r.enabled { "[x]" } else { "[ ]" };
                    let prefix = if i == self.rule_index { "▸ " } else { "  " };
                    let style = if i == self.rule_index {
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    };
                    ListItem::new(format!(
                        "{prefix}{en} {}  |  proc: {}  |  title: {}  ->  {}",
                        r.display_label(),
                        r.process,
                        if r.title_contains.is_empty() {
                            "*"
                        } else {
                            &r.title_contains
                        },
                        r.config_path
                    ))
                    .style(style)
                })
                .collect()
        };
        let list = List::new(items).block(
            Block::default()
                .title(" Rules (↑/↓: Select, Enter: Toggle, p: Cycle Profile, n: New, d: Delete) ")
                .borders(Borders::ALL),
        );
        f.render_widget(list, rows[1]);
    }

    fn render_preferences_tab(&self, f: &mut Frame, area: Rect) {
        let t = self.t();
        let check = |b: bool| if b { "[x]" } else { "[ ]" };
        let theme_label = match self.app_config.theme {
            ThemePreference::Dark => t.theme_dark,
            ThemePreference::Light => t.theme_light,
        };
        let path_display = match &self.edit {
            EditMode::KeymapPath { buffer } => format!("{buffer}▏"),
            _ => self.keymap_path.display().to_string(),
        };

        let items = [
            format!(
                "{} {}",
                t.pref_language,
                self.app_config.language.display_name()
            ),
            format!("{} {}", t.pref_theme, theme_label),
            format!(
                "{} {} {}",
                t.pref_auto_start,
                check(self.app_config.auto_start_mapping),
                t.pref_auto_start_desc
            ),
            format!(
                "{} {} {}",
                t.pref_side_wheel,
                check(self.app_config.side_wheel_scroll),
                t.pref_side_wheel_desc
            ),
            format!(
                "{} {} {}",
                t.pref_remember_path,
                check(self.app_config.remember_keymap_path),
                t.pref_remember_path_desc
            ),
            format!("{} {} (Enter: Edit)", t.label_config_file, path_display),
        ];

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(10), Constraint::Length(4)])
            .split(area);

        let list_items: Vec<ListItem> = items
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let style = if i == self.pref_index {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                let prefix = if i == self.pref_index { "▸ " } else { "  " };
                ListItem::new(format!("{prefix}{text}")).style(style)
            })
            .collect();

        let list = List::new(list_items).block(
            Block::default()
                .title(format!(" {} (↑/↓, Enter) ", t.pref_title))
                .borders(Borders::ALL),
        );
        f.render_widget(list, rows[0]);

        let info = Paragraph::new(vec![
            Line::from(format!(
                "{} {}",
                t.pref_app_config_path,
                self.app_config_path.display()
            )),
            Line::from(Span::styled(
                t.pref_save_hint,
                Style::default().fg(Color::DarkGray),
            )),
        ])
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
        f.render_widget(info, rows[1]);
    }

    fn render_about_tab(&self, f: &mut Frame, area: Rect) {
        let t = self.t();
        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    "petit ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("{} v{}", t.about_version, env!("CARGO_PKG_VERSION"))),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                t.about_tagline,
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(t.about_description),
            Line::from(""),
            Line::from(Span::styled(
                t.about_features_title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        ];
        for feat in t.about_features {
            lines.push(Line::from(format!("  • {feat}")));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            t.about_tech_title,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(
            "  Rust · gilrs · enigo · eframe/egui · ratatui/crossterm · serde + toml",
        ));

        let about = Paragraph::new(lines)
            .block(
                Block::default()
                    .title(format!(" {} ", t.tab_about))
                    .borders(Borders::ALL),
            )
            .wrap(Wrap { trim: true });
        f.render_widget(about, area);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_stick_panel(
    f: &mut Frame,
    area: Rect,
    t: &'static Strings,
    title: &str,
    stick: &StickConfig,
    default_dz: f32,
    live: (f32, f32),
    selected: bool,
) {
    let border_style = if selected {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let block = Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_style(border_style);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let sub = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Min(4),
        ])
        .split(inner);

    let x_ratio = ((live.0 + 1.0) * 0.5).clamp(0.0, 1.0) as f64;
    let y_ratio = ((live.1 + 1.0) * 0.5).clamp(0.0, 1.0) as f64;

    f.render_widget(
        Gauge::default()
            .label(format!("X: {:+.2}", live.0))
            .ratio(x_ratio)
            .gauge_style(Style::default().fg(Color::Cyan)),
        sub[0],
    );
    f.render_widget(
        Gauge::default()
            .label(format!("Y: {:+.2}", live.1))
            .ratio(y_ratio)
            .gauge_style(Style::default().fg(Color::Green)),
        sub[1],
    );

    let mut lines = Vec::new();
    match stick {
        StickConfig::None => {
            lines.push(Line::from(format!("{} {}", t.label_mode, t.mode_none)));
            lines.push(Line::from(t.stick_disabled_hint));
        }
        StickConfig::Keys {
            deadzone,
            up,
            down,
            left,
            right,
        } => {
            lines.push(Line::from(format!("{} {}", t.label_mode, t.mode_keys)));
            lines.push(Line::from(format!(
                "Deadzone: {:.2} (+/-)",
                deadzone.unwrap_or(default_dz)
            )));
            lines.push(Line::from(format!(
                "Up: {}  Down: {}",
                up.as_deref().unwrap_or("—"),
                down.as_deref().unwrap_or("—")
            )));
            lines.push(Line::from(format!(
                "Left: {}  Right: {}",
                left.as_deref().unwrap_or("—"),
                right.as_deref().unwrap_or("—")
            )));
        }
        StickConfig::Mouse {
            deadzone,
            sensitivity,
            curve,
            invert_x,
            invert_y,
        } => {
            lines.push(Line::from(format!("{} {}", t.label_mode, t.mode_mouse)));
            lines.push(Line::from(format!(
                "Deadzone: {:.2}",
                deadzone.unwrap_or(default_dz)
            )));
            lines.push(Line::from(format!(
                "{} {:.0} px/s (+/-)",
                t.label_sensitivity, sensitivity
            )));
            lines.push(Line::from(format!("{} {:.2}", t.label_curve, curve)));
            lines.push(Line::from(format!(
                "Invert X: {invert_x}  Y: {invert_y} (i)"
            )));
        }
        StickConfig::Scroll {
            deadzone,
            speed,
            invert_x,
            invert_y,
        } => {
            lines.push(Line::from(format!("{} {}", t.label_mode, t.mode_scroll)));
            lines.push(Line::from(format!(
                "Deadzone: {:.2}",
                deadzone.unwrap_or(default_dz)
            )));
            lines.push(Line::from(format!(
                "{} {:.1} /s (+/-)",
                t.label_scroll_speed, speed
            )));
            lines.push(Line::from(format!(
                "Invert H: {invert_x}  V: {invert_y} (i)"
            )));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "←/→: Select Stick  │  m: Cycle Mode",
        Style::default().fg(Color::DarkGray),
    )));

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), sub[2]);
}

pub fn run_tui(cli_keymap_path: Option<PathBuf>, debug: bool) -> Result<(), String> {
    let app_config_path = AppConfig::default_path();
    let (app_config, app_cfg_warn) = AppConfig::load_or_default(&app_config_path);
    let loc = app_config.language;
    let keymap_path = app_config.resolve_keymap_path(cli_keymap_path);

    let path_display = keymap_path.display().to_string();
    let (mut raw_config, mut notice) = if keymap_path.exists() {
        match RawConfig::from_file(&keymap_path) {
            Ok(cfg) => (
                cfg,
                Some((false, loc.text().notice_loaded(loc, &path_display))),
            ),
            Err(e) => (
                RawConfig::recommended(),
                Some((
                    true,
                    loc.text().notice_load_fallback(loc, &e.to_string()),
                )),
            ),
        }
    } else {
        (
            RawConfig::recommended(),
            Some((
                false,
                loc.text().notice_missing_default(loc, &path_display),
            )),
        )
    };

    if let Some(warn) = app_cfg_warn {
        notice = Some((true, warn));
    }

    if debug {
        raw_config.general.log_events = true;
    }

    let validated = Config::try_from_raw(raw_config.clone())
        .unwrap_or_else(|_| Config::try_from_raw(RawConfig::recommended()).expect("default valid"));

    let engine = MapperEngine::start(
        validated,
        app_config.auto_start_mapping,
        app_config.auto_switch_enabled,
        app_config.switch_rules.clone(),
    );

    let _guard = TerminalGuard;
    let mut terminal = TerminalGuard::enter()?;

    let mut app = TuiApp {
        app_config_path,
        app_config,
        keymap_path,
        raw: raw_config.clone(),
        saved_raw: raw_config,
        engine,
        tab: TuiTab::Buttons,
        button_index: 0,
        stick_side_right: false,
        rule_index: 0,
        pref_index: 0,
        edit: EditMode::None,
        notice,
        should_quit: false,
    };

    while !app.should_quit {
        let status = app.engine.snapshot();
        terminal
            .draw(|f| app.render(f, &status))
            .map_err(|e| format!("TUI draw error: {e}"))?;

        if event::poll(Duration::from_millis(33))
            .map_err(|e| format!("Terminal poll error: {e}"))?
        {
            if let TermEvent::Key(key) =
                event::read().map_err(|e| format!("Terminal read error: {e}"))?
            {
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key.code, key.modifiers, &status);
                }
            }
        }
    }

    app.engine.shutdown();
    Ok(())
}
