use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use gilrs::Button as GamepadButton;
use serde::{Deserialize, Serialize};

use crate::foreground::ForegroundApp;
use crate::i18n::Locale;

/// Canonical gamepad button metadata: (config key, human-friendly label, group).
pub const BUTTON_SPECS: &[(&str, &str, &str)] = &[
    // Face buttons
    ("South", "South (A / Cross)", "Face"),
    ("East", "East (B / Circle)", "Face"),
    ("West", "West (X / Square)", "Face"),
    ("North", "North (Y / Triangle)", "Face"),
    // Shoulders & Triggers
    ("LeftTrigger", "LB / L1", "Triggers"),
    ("RightTrigger", "RB / R1", "Triggers"),
    ("LeftTrigger2", "LT / L2", "Triggers"),
    ("RightTrigger2", "RT / R2", "Triggers"),
    // D-Pad
    ("DPadUp", "D-Pad Up", "D-Pad"),
    ("DPadDown", "D-Pad Down", "D-Pad"),
    ("DPadLeft", "D-Pad Left", "D-Pad"),
    ("DPadRight", "D-Pad Right", "D-Pad"),
    // Menu & Sticks
    ("LeftThumb", "L3 (Left Stick Click)", "Menu & Sticks"),
    ("RightThumb", "R3 (Right Stick Click)", "Menu & Sticks"),
    ("Start", "Start / Menu", "Menu & Sticks"),
    ("Select", "Select / View", "Menu & Sticks"),
    ("Mode", "Guide / Home", "Menu & Sticks"),
];

/// Built-in profiles that can be loaded directly or targeted by Fast Switch rules
/// via `builtin:desktop`, `builtin:navigation`, and `builtin:disabled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinProfile {
    Desktop,
    Navigation,
    Disabled,
}

impl BuiltinProfile {
    pub fn token(self) -> &'static str {
        match self {
            BuiltinProfile::Desktop => "builtin:desktop",
            BuiltinProfile::Navigation => "builtin:navigation",
            BuiltinProfile::Disabled => "builtin:disabled",
        }
    }

    pub fn parse_token(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "builtin:desktop" | "desktop" => Some(BuiltinProfile::Desktop),
            "builtin:navigation" | "navigation" => Some(BuiltinProfile::Navigation),
            "builtin:disabled" | "disabled" => Some(BuiltinProfile::Disabled),
            _ => None,
        }
    }

    pub fn raw_config(self) -> RawConfig {
        match self {
            BuiltinProfile::Desktop => RawConfig::desktop_preset(),
            BuiltinProfile::Navigation => RawConfig::navigation_preset(),
            BuiltinProfile::Disabled => RawConfig::default(),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Rule for automatically fast-switching keymap profiles based on the foreground application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchRule {
    /// Friendly label for the rule (e.g. "Browser", "Elden Ring").
    #[serde(default)]
    pub name: String,
    /// Case-insensitive match against executable name (e.g. "chrome.exe" or "eldenring").
    #[serde(default)]
    pub process: String,
    /// Optional case-insensitive substring match against window title.
    #[serde(default)]
    pub title_contains: String,
    /// Path to the keymap TOML file to switch to when matched.
    #[serde(default)]
    pub config_path: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for SwitchRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            process: String::new(),
            title_contains: String::new(),
            config_path: String::new(),
            enabled: true,
        }
    }
}

impl SwitchRule {
    pub fn matches(&self, app: &ForegroundApp) -> bool {
        if !self.enabled || self.config_path.trim().is_empty() {
            return false;
        }
        let proc_pat = self.process.trim().to_ascii_lowercase();
        let title_pat = self.title_contains.trim().to_ascii_lowercase();
        if proc_pat.is_empty() && title_pat.is_empty() {
            return false;
        }

        if !proc_pat.is_empty() {
            let app_proc = app.process_name.to_ascii_lowercase();
            let app_stem = app_proc.strip_suffix(".exe").unwrap_or(&app_proc);
            if app_proc != proc_pat && app_stem != proc_pat && !app_proc.contains(&proc_pat) {
                return false;
            }
        }

        if !title_pat.is_empty() {
            let app_title = app.window_title.to_ascii_lowercase();
            if !app_title.contains(&title_pat) {
                return false;
            }
        }

        true
    }

    pub fn display_label(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.trim().to_string()
        } else if !self.process.trim().is_empty() {
            self.process.trim().to_string()
        } else {
            self.config_path.trim().to_string()
        }
    }
}

/// Application-level preferences stored separately from keymap profiles (e.g. `%APPDATA%/petit/app.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Locale,
    pub theme: ThemePreference,
    pub ui_scale: f32,
    pub auto_start_mapping: bool,
    pub side_wheel_scroll: bool,
    /// Whether to remember and auto-load `last_keymap_path` on launch.
    pub remember_keymap_path: bool,
    /// Last keymap TOML file loaded/saved when `remember_keymap_path` is enabled.
    pub last_keymap_path: Option<String>,
    /// Whether automatic foreground-app profile switching is enabled.
    pub auto_switch_enabled: bool,
    /// Ordered list of foreground-app fast-switch rules (first match wins).
    pub switch_rules: Vec<SwitchRule>,
    /// Whether the user has completed or skipped the first-run onboarding tutorial.
    pub onboarding_completed: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Locale::ZhCn,
            theme: ThemePreference::Dark,
            ui_scale: 1.0,
            auto_start_mapping: true,
            side_wheel_scroll: true,
            remember_keymap_path: false,
            last_keymap_path: None,
            auto_switch_enabled: false,
            switch_rules: Vec::new(),
            onboarding_completed: false,
        }
    }
}

impl AppConfig {
    /// Resolve which keymap path to open on launch.
    pub fn resolve_keymap_path(&self, cli_path: Option<PathBuf>) -> PathBuf {
        cli_path
            .or_else(|| {
                if self.remember_keymap_path {
                    self.last_keymap_path
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(PathBuf::from)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| PathBuf::from("config.toml"))
    }
    /// Returns the OS-appropriate path for application preferences (`app.toml`).
    pub fn default_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        if let Ok(appdata) = env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("petit").join("app.toml");
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
                if !xdg.trim().is_empty() {
                    return PathBuf::from(xdg).join("petit").join("app.toml");
                }
            }
            if let Ok(home) = env::var("HOME") {
                if !home.trim().is_empty() {
                    return PathBuf::from(home)
                        .join(".config")
                        .join("petit")
                        .join("app.toml");
                }
            }
        }

        PathBuf::from("petit.app.toml")
    }

    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        if !path.exists() {
            return (Self::default(), None);
        }
        match fs::read_to_string(path) {
            Ok(content) => match toml::from_str::<Self>(&content) {
                Ok(cfg) => (cfg, None),
                Err(e) => (
                    Self::default(),
                    Some(format!(
                        "Failed to parse app config '{}': {e}",
                        path.display()
                    )),
                ),
            },
            Err(e) => (
                Self::default(),
                Some(format!(
                    "Failed to read app config '{}': {e}",
                    path.display()
                )),
            ),
        }
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| {
                    ConfigError(format!(
                        "Failed to create config directory '{}': {e}",
                        parent.display()
                    ))
                })?;
            }
        }
        let content = toml::to_string_pretty(self)
            .map_err(|e| ConfigError(format!("Failed to serialize app config: {e}")))?;
        fs::write(path, content).map_err(|e| {
            ConfigError(format!(
                "Failed to write app config '{}': {e}",
                path.display()
            ))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
}

/// Keymap profile TOML configuration (pure gamepad -> keyboard/mouse mapping, no app UI settings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RawConfig {
    pub general: GeneralConfig,
    pub triggers: TriggerConfig,
    pub left_stick: StickConfig,
    pub right_stick: StickConfig,
    pub buttons: BTreeMap<String, String>,
}

impl Default for RawConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            triggers: TriggerConfig::default(),
            left_stick: StickConfig::default(),
            right_stick: StickConfig::default(),
            buttons: BTreeMap::new(),
        }
    }
}

impl RawConfig {
    /// Returns the recommended starter configuration (`Desktop` profile).
    pub fn recommended() -> Self {
        Self::desktop_preset()
    }

    /// Built-in `Desktop` profile: general mouse & keyboard desktop control.
    pub fn desktop_preset() -> Self {
        Self::from_toml_str(DESKTOP_PROFILE_TEMPLATE).unwrap_or_default()
    }

    /// Built-in `Navigation` profile: Game Bar style focus navigation.
    pub fn navigation_preset() -> Self {
        Self::from_toml_str(NAVIGATION_PROFILE_TEMPLATE).unwrap_or_default()
    }

    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path).map_err(|e| {
            ConfigError(format!(
                "Failed to read config file '{}': {e}",
                path.display()
            ))
        })?;
        Self::from_toml_str(&content)
    }

    pub fn from_toml_str(content: &str) -> Result<Self, ConfigError> {
        toml::from_str(content)
            .map_err(|e| ConfigError(format!("Failed to parse TOML config: {e}")))
    }

    pub fn to_toml_string(&self) -> Result<String, ConfigError> {
        toml::to_string_pretty(self)
            .map_err(|e| ConfigError(format!("Failed to serialize TOML config: {e}")))
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), ConfigError> {
        let toml_str = self.to_toml_string()?;
        fs::write(path, toml_str).map_err(|e| {
            ConfigError(format!(
                "Failed to write config file '{}': {e}",
                path.display()
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// Main loop update frequency in Hz (used for smooth stick-to-mouse / scroll updates).
    pub poll_rate_hz: u32,
    /// Global default analog deadzone in [0.0, 0.99].
    pub deadzone: f32,
    /// Optional 0-based index of a specific gamepad to listen to. If omitted, listens to all.
    pub gamepad_index: Option<usize>,
    /// Print incoming gamepad events to stdout for debugging / mapping discovery.
    pub log_events: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            poll_rate_hz: 120,
            deadzone: 0.15,
            gamepad_index: None,
            log_events: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TriggerConfig {
    /// Activation threshold for analog triggers (LeftZ / RightZ / LT2 / RT2) in (0.0, 1.0].
    pub threshold: f32,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self { threshold: 0.25 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum StickConfig {
    None,
    Keys {
        deadzone: Option<f32>,
        up: Option<String>,
        down: Option<String>,
        left: Option<String>,
        right: Option<String>,
    },
    Mouse {
        deadzone: Option<f32>,
        /// Max cursor speed in pixels per second at full stick deflection.
        #[serde(default = "default_mouse_sensitivity")]
        sensitivity: f32,
        /// Response curve exponent (>= 1.0 gives finer control near center).
        #[serde(default = "default_mouse_curve")]
        curve: f32,
        #[serde(default)]
        invert_x: bool,
        #[serde(default)]
        invert_y: bool,
    },
    Scroll {
        deadzone: Option<f32>,
        /// Max scroll steps per second at full stick deflection.
        #[serde(default = "default_scroll_speed")]
        speed: f32,
        #[serde(default)]
        invert_x: bool,
        #[serde(default)]
        invert_y: bool,
    },
}

impl Default for StickConfig {
    fn default() -> Self {
        Self::None
    }
}

fn default_mouse_sensitivity() -> f32 {
    900.0
}

fn default_mouse_curve() -> f32 {
    1.6
}

fn default_scroll_speed() -> f32 {
    14.0
}

/// Validated, ready-to-execute configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub general: GeneralConfig,
    pub trigger_threshold: f32,
    pub left_stick: StickBinding,
    pub right_stick: StickBinding,
    pub buttons: HashMap<GamepadButton, Action>,
}

#[derive(Debug, Clone)]
pub enum StickBinding {
    None,
    Keys {
        deadzone: f32,
        up: Option<Action>,
        down: Option<Action>,
        left: Option<Action>,
        right: Option<Action>,
    },
    Mouse {
        deadzone: f32,
        sensitivity: f32,
        curve: f32,
        invert_x: bool,
        invert_y: bool,
    },
    Scroll {
        deadzone: f32,
        speed: f32,
        invert_x: bool,
        invert_y: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Key(KeyName),
    Combo(Vec<KeyName>),
    MouseButton(MouseBtn),
    Scroll { axis: ScrollAxis, amount: i32 },
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyName {
    Char(char),
    Digit(u8),
    F(u8),
    Enter,
    Tab,
    Space,
    Backspace,
    Escape,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Shift,
    LShift,
    RShift,
    Ctrl,
    LCtrl,
    RCtrl,
    Alt,
    Meta,
    CapsLock,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    PrintScreen,
}

#[derive(Debug)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let raw = RawConfig::from_file(path)?;
        Self::try_from_raw(raw)
    }

    #[cfg(test)]
    pub fn from_toml_str(content: &str) -> Result<Self, ConfigError> {
        let raw = RawConfig::from_toml_str(content)?;
        Self::try_from_raw(raw)
    }

    pub fn try_from_raw(raw: RawConfig) -> Result<Self, ConfigError> {
        if raw.general.poll_rate_hz == 0 || raw.general.poll_rate_hz > 1000 {
            return Err(ConfigError(format!(
                "general.poll_rate_hz must be between 1 and 1000, got {}",
                raw.general.poll_rate_hz
            )));
        }
        validate_deadzone("general.deadzone", raw.general.deadzone)?;

        if !(0.0 < raw.triggers.threshold && raw.triggers.threshold <= 1.0) {
            return Err(ConfigError(format!(
                "triggers.threshold must be in (0.0, 1.0], got {}",
                raw.triggers.threshold
            )));
        }

        let default_dz = raw.general.deadzone;
        let left_stick = parse_stick_config("left_stick", raw.left_stick, default_dz)?;
        let right_stick = parse_stick_config("right_stick", raw.right_stick, default_dz)?;

        let mut buttons = HashMap::new();
        for (btn_str, act_str) in raw.buttons {
            if act_str.trim().is_empty() {
                continue;
            }
            let button = parse_gamepad_button(&btn_str).ok_or_else(|| {
                ConfigError(format!(
                    "Unknown gamepad button '{btn_str}' in [buttons]"
                ))
            })?;
            let action = parse_action(&act_str).map_err(|e| {
                ConfigError(format!(
                    "Invalid action '{act_str}' for button '{btn_str}': {e}"
                ))
            })?;
            buttons.insert(button, action);
        }

        Ok(Self {
            general: raw.general,
            trigger_threshold: raw.triggers.threshold,
            left_stick,
            right_stick,
            buttons,
        })
    }
}

fn validate_deadzone(field: &str, dz: f32) -> Result<(), ConfigError> {
    if !(0.0..1.0).contains(&dz) {
        return Err(ConfigError(format!(
            "{field} must be in [0.0, 1.0), got {dz}"
        )));
    }
    Ok(())
}

fn parse_stick_config(
    name: &str,
    raw: StickConfig,
    default_dz: f32,
) -> Result<StickBinding, ConfigError> {
    match raw {
        StickConfig::None => Ok(StickBinding::None),
        StickConfig::Keys {
            deadzone,
            up,
            down,
            left,
            right,
        } => {
            let dz = deadzone.unwrap_or(default_dz);
            validate_deadzone(&format!("{name}.deadzone"), dz)?;
            let parse_opt = |dir: &str, val: Option<String>| -> Result<Option<Action>, ConfigError> {
                match val {
                    Some(s) if !s.trim().is_empty() => parse_action(&s)
                        .map(Some)
                        .map_err(|e| ConfigError(format!("Invalid {name}.{dir} action '{s}': {e}"))),
                    _ => Ok(None),
                }
            };
            Ok(StickBinding::Keys {
                deadzone: dz,
                up: parse_opt("up", up)?,
                down: parse_opt("down", down)?,
                left: parse_opt("left", left)?,
                right: parse_opt("right", right)?,
            })
        }
        StickConfig::Mouse {
            deadzone,
            sensitivity,
            curve,
            invert_x,
            invert_y,
        } => {
            let dz = deadzone.unwrap_or(default_dz);
            validate_deadzone(&format!("{name}.deadzone"), dz)?;
            if sensitivity <= 0.0 {
                return Err(ConfigError(format!(
                    "{name}.sensitivity must be > 0, got {sensitivity}"
                )));
            }
            if curve <= 0.0 {
                return Err(ConfigError(format!(
                    "{name}.curve must be > 0, got {curve}"
                )));
            }
            Ok(StickBinding::Mouse {
                deadzone: dz,
                sensitivity,
                curve,
                invert_x,
                invert_y,
            })
        }
        StickConfig::Scroll {
            deadzone,
            speed,
            invert_x,
            invert_y,
        } => {
            let dz = deadzone.unwrap_or(default_dz);
            validate_deadzone(&format!("{name}.deadzone"), dz)?;
            if speed <= 0.0 {
                return Err(ConfigError(format!(
                    "{name}.speed must be > 0, got {speed}"
                )));
            }
            Ok(StickBinding::Scroll {
                deadzone: dz,
                speed,
                invert_x,
                invert_y,
            })
        }
    }
}

pub fn parse_gamepad_button(s: &str) -> Option<GamepadButton> {
    let norm = normalize_ident(s);
    match norm.as_str() {
        "south" | "a" | "cross" => Some(GamepadButton::South),
        "east" | "b" | "circle" => Some(GamepadButton::East),
        "north" | "y" | "triangle" => Some(GamepadButton::North),
        "west" | "x" | "square" => Some(GamepadButton::West),
        "c" => Some(GamepadButton::C),
        "z" => Some(GamepadButton::Z),
        "lefttrigger" | "lb" | "l1" | "leftshoulder" => Some(GamepadButton::LeftTrigger),
        "lefttrigger2" | "lt" | "l2" => Some(GamepadButton::LeftTrigger2),
        "righttrigger" | "rb" | "r1" | "rightshoulder" => Some(GamepadButton::RightTrigger),
        "righttrigger2" | "rt" | "r2" => Some(GamepadButton::RightTrigger2),
        "select" | "back" | "view" | "share" => Some(GamepadButton::Select),
        "start" | "menu" | "options" => Some(GamepadButton::Start),
        "mode" | "guide" | "home" | "xbox" | "ps" => Some(GamepadButton::Mode),
        "leftthumb" | "l3" | "lstick" => Some(GamepadButton::LeftThumb),
        "rightthumb" | "r3" | "rstick" => Some(GamepadButton::RightThumb),
        "dpadup" | "up" => Some(GamepadButton::DPadUp),
        "dpaddown" | "down" => Some(GamepadButton::DPadDown),
        "dpadleft" | "left" => Some(GamepadButton::DPadLeft),
        "dpadright" | "right" => Some(GamepadButton::DPadRight),
        _ => None,
    }
}

pub fn canonical_button_name(btn: GamepadButton) -> &'static str {
    match btn {
        GamepadButton::South => "South",
        GamepadButton::East => "East",
        GamepadButton::North => "North",
        GamepadButton::West => "West",
        GamepadButton::C => "C",
        GamepadButton::Z => "Z",
        GamepadButton::LeftTrigger => "LeftTrigger",
        GamepadButton::LeftTrigger2 => "LeftTrigger2",
        GamepadButton::RightTrigger => "RightTrigger",
        GamepadButton::RightTrigger2 => "RightTrigger2",
        GamepadButton::Select => "Select",
        GamepadButton::Start => "Start",
        GamepadButton::Mode => "Mode",
        GamepadButton::LeftThumb => "LeftThumb",
        GamepadButton::RightThumb => "RightThumb",
        GamepadButton::DPadUp => "DPadUp",
        GamepadButton::DPadDown => "DPadDown",
        GamepadButton::DPadLeft => "DPadLeft",
        GamepadButton::DPadRight => "DPadRight",
        GamepadButton::Unknown => "Unknown",
    }
}

pub fn parse_action(s: &str) -> Result<Action, String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err("action cannot be empty".to_string());
    }

    if let Some((prefix, rest)) = trimmed.split_once(':') {
        match prefix.trim().to_ascii_lowercase().as_str() {
            "key" => Ok(Action::Key(parse_key_name(rest)?)),
            "combo" => {
                let mut keys = Vec::new();
                for part in rest.split('+') {
                    let part = part.trim();
                    if part.is_empty() {
                        return Err(format!("empty key in combo '{rest}'"));
                    }
                    keys.push(parse_key_name(part)?);
                }
                if keys.is_empty() {
                    return Err("combo must contain at least one key".to_string());
                }
                Ok(Action::Combo(keys))
            }
            "mouse" => Ok(Action::MouseButton(parse_mouse_button(rest)?)),
            "scroll" => parse_scroll_action(rest),
            "text" => {
                if rest.is_empty() {
                    return Err("text action cannot be empty".to_string());
                }
                Ok(Action::Text(rest.to_string()))
            }
            other => Err(format!(
                "unknown action prefix '{other}' (expected key, combo, mouse, scroll, or text)"
            )),
        }
    } else if trimmed.contains('+') && trimmed.len() > 1 {
        let mut keys = Vec::new();
        for part in trimmed.split('+') {
            keys.push(parse_key_name(part.trim())?);
        }
        Ok(Action::Combo(keys))
    } else {
        Ok(Action::Key(parse_key_name(trimmed)?))
    }
}

fn parse_mouse_button(s: &str) -> Result<MouseBtn, String> {
    match normalize_ident(s).as_str() {
        "left" | "l" | "lmb" => Ok(MouseBtn::Left),
        "right" | "r" | "rmb" => Ok(MouseBtn::Right),
        "middle" | "m" | "mmb" => Ok(MouseBtn::Middle),
        "back" | "x1" | "mouse4" => Ok(MouseBtn::Back),
        "forward" | "x2" | "mouse5" => Ok(MouseBtn::Forward),
        _ => Err(format!("unknown mouse button '{s}'")),
    }
}

fn parse_scroll_action(s: &str) -> Result<Action, String> {
    let parts: Vec<&str> = s.split(':').collect();
    let dir = normalize_ident(parts[0]);
    let steps: i32 = if parts.len() >= 2 {
        parts[1]
            .trim()
            .parse::<i32>()
            .map_err(|_| format!("invalid scroll step count '{}'", parts[1]))?
            .abs()
            .max(1)
    } else {
        1
    };

    match dir.as_str() {
        "up" => Ok(Action::Scroll {
            axis: ScrollAxis::Vertical,
            amount: -steps,
        }),
        "down" => Ok(Action::Scroll {
            axis: ScrollAxis::Vertical,
            amount: steps,
        }),
        "left" => Ok(Action::Scroll {
            axis: ScrollAxis::Horizontal,
            amount: -steps,
        }),
        "right" => Ok(Action::Scroll {
            axis: ScrollAxis::Horizontal,
            amount: steps,
        }),
        _ => Err(format!(
            "unknown scroll direction '{}' (expected up, down, left, right)",
            parts[0]
        )),
    }
}

pub fn parse_key_name(s: &str) -> Result<KeyName, String> {
    let trimmed = s.trim();
    if trimmed.chars().count() == 1 {
        let ch = trimmed.chars().next().unwrap();
        if ch.is_ascii_alphabetic() {
            return Ok(KeyName::Char(ch.to_ascii_lowercase()));
        }
        if ch.is_ascii_digit() {
            return Ok(KeyName::Digit(ch as u8 - b'0'));
        }
        return Ok(KeyName::Char(ch));
    }

    let norm = normalize_ident(trimmed);
    if let Some(num_str) = norm.strip_prefix('f') {
        if let Ok(n) = num_str.parse::<u8>() {
            if (1..=20).contains(&n) {
                return Ok(KeyName::F(n));
            }
        }
    }

    match norm.as_str() {
        "enter" | "return" => Ok(KeyName::Enter),
        "tab" => Ok(KeyName::Tab),
        "space" | "spacebar" => Ok(KeyName::Space),
        "backspace" | "bs" => Ok(KeyName::Backspace),
        "esc" | "escape" => Ok(KeyName::Escape),
        "del" | "delete" => Ok(KeyName::Delete),
        "ins" | "insert" => Ok(KeyName::Insert),
        "home" => Ok(KeyName::Home),
        "end" => Ok(KeyName::End),
        "pageup" | "pgup" => Ok(KeyName::PageUp),
        "pagedown" | "pgdn" | "pgdown" => Ok(KeyName::PageDown),
        "up" | "uparrow" => Ok(KeyName::Up),
        "down" | "downarrow" => Ok(KeyName::Down),
        "left" | "leftarrow" => Ok(KeyName::Left),
        "right" | "rightarrow" => Ok(KeyName::Right),
        "shift" => Ok(KeyName::Shift),
        "lshift" | "leftshift" => Ok(KeyName::LShift),
        "rshift" | "rightshift" => Ok(KeyName::RShift),
        "ctrl" | "control" => Ok(KeyName::Ctrl),
        "lctrl" | "lcontrol" | "leftctrl" | "leftcontrol" => Ok(KeyName::LCtrl),
        "rctrl" | "rcontrol" | "rightctrl" | "rightcontrol" => Ok(KeyName::RCtrl),
        "alt" | "option" => Ok(KeyName::Alt),
        "meta" | "win" | "windows" | "super" | "cmd" | "command" => Ok(KeyName::Meta),
        "capslock" | "caps" => Ok(KeyName::CapsLock),
        "volumeup" | "volup" => Ok(KeyName::VolumeUp),
        "volumedown" | "voldown" => Ok(KeyName::VolumeDown),
        "volumemute" | "mute" => Ok(KeyName::VolumeMute),
        "playpause" | "mediaplaypause" => Ok(KeyName::MediaPlayPause),
        "nexttrack" | "medianext" | "medianexttrack" => Ok(KeyName::MediaNext),
        "prevtrack" | "mediaprev" | "mediaprevtrack" => Ok(KeyName::MediaPrev),
        "printscreen" | "prtsc" | "printscr" => Ok(KeyName::PrintScreen),
        _ => Err(format!("unknown key '{trimmed}'")),
    }
}

fn normalize_ident(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Default example configuration template (`Desktop` profile) used by `--init` and GUI defaults.
pub const DEFAULT_CONFIG_TEMPLATE: &str = DESKTOP_PROFILE_TEMPLATE;

pub const DESKTOP_PROFILE_TEMPLATE: &str = r#"# petit - Desktop Profile (General Mouse & Keyboard Control)

[general]
poll_rate_hz = 120
deadzone = 0.15
log_events = false

[triggers]
threshold = 0.25

# Left stick -> Scroll wheel
[left_stick]
mode = "scroll"
deadzone = 0.18
speed = 14.0
invert_x = false
invert_y = false

# Right stick -> Mouse cursor movement
[right_stick]
mode = "mouse"
deadzone = 0.12
sensitivity = 900.0
curve = 1.6
invert_x = false
invert_y = false

[buttons]
# Face buttons (A=Enter, B=Esc, X=Backspace, Y=Space)
South = "key:enter"
East = "key:esc"
West = "key:backspace"
North = "key:space"

# Shoulders & triggers (LB=Shift+Tab, RB=Tab, LT=Right Click, RT=Left Click)
LeftTrigger = "combo:shift+tab"
RightTrigger = "key:tab"
LeftTrigger2 = "mouse:right"
RightTrigger2 = "mouse:left"

# Stick clicks (L3=Middle Click, R3=Left Click)
LeftThumb = "mouse:middle"
RightThumb = "mouse:left"

# Menu buttons (View=Alt+Tab, Menu=Win; Guide is reserved for the OS)
Select = "combo:alt+tab"
Start = "key:win"

# D-Pad -> Arrow keys
DPadUp = "key:up"
DPadDown = "key:down"
DPadLeft = "key:left"
DPadRight = "key:right"
"#;

pub const NAVIGATION_PROFILE_TEMPLATE: &str = r#"# petit - Navigation Profile (Game Bar Style Focus Navigation)

[general]
poll_rate_hz = 120
deadzone = 0.18
log_events = false

[triggers]
threshold = 0.25

# Left stick -> Arrow key focus navigation
[left_stick]
mode = "keys"
deadzone = 0.22
up = "key:up"
down = "key:down"
left = "key:left"
right = "key:right"

# Right stick -> Scroll wheel
[right_stick]
mode = "scroll"
deadzone = 0.18
speed = 14.0
invert_x = false
invert_y = false

[buttons]
# Face buttons (A=Enter, B=Esc, X=Backspace, Y=Space)
South = "key:enter"
East = "key:esc"
West = "key:backspace"
North = "key:space"

# Shoulders & triggers (LB=Shift+Tab, RB=Tab, LT=PageUp, RT=PageDown)
LeftTrigger = "combo:shift+tab"
RightTrigger = "key:tab"
LeftTrigger2 = "key:pageup"
RightTrigger2 = "key:pagedown"

# Stick clicks
LeftThumb = "key:home"
RightThumb = "key:end"

# Menu buttons (View=Alt+Tab, Menu=Win; Guide is reserved for the OS)
Select = "combo:alt+tab"
Start = "key:win"

# D-Pad -> Arrow keys
DPadUp = "key:up"
DPadDown = "key:down"
DPadLeft = "key:left"
DPadRight = "key:right"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_template() {
        let cfg = Config::from_toml_str(DEFAULT_CONFIG_TEMPLATE).expect("template must parse");
        assert_eq!(cfg.general.poll_rate_hz, 120);
        assert_eq!(
            cfg.buttons.get(&GamepadButton::South),
            Some(&Action::Key(KeyName::Enter))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::East),
            Some(&Action::Key(KeyName::Escape))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::West),
            Some(&Action::Key(KeyName::Backspace))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::North),
            Some(&Action::Key(KeyName::Space))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::LeftTrigger),
            Some(&Action::Combo(vec![KeyName::Shift, KeyName::Tab]))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::RightTrigger2),
            Some(&Action::MouseButton(MouseBtn::Left))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::Select),
            Some(&Action::Combo(vec![KeyName::Alt, KeyName::Tab]))
        );
        assert_eq!(
            cfg.buttons.get(&GamepadButton::Start),
            Some(&Action::Key(KeyName::Meta))
        );
        assert!(!cfg.buttons.contains_key(&GamepadButton::Mode));

        let nav = Config::try_from_raw(RawConfig::navigation_preset()).expect("navigation valid");
        assert_eq!(
            nav.buttons.get(&GamepadButton::LeftTrigger2),
            Some(&Action::Key(KeyName::PageUp))
        );
    }

    #[test]
    fn roundtrip_serialize_raw_config() {
        let raw = RawConfig::recommended();
        let serialized = raw.to_toml_string().expect("serialize");
        assert!(!serialized.contains("[ui]"));
        let parsed = RawConfig::from_toml_str(&serialized).expect("re-parse");
        assert_eq!(raw, parsed);
        Config::try_from_raw(parsed).expect("validate roundtrip");
    }

    #[test]
    fn roundtrip_serialize_app_config() {
        let app = AppConfig {
            language: Locale::JaJp,
            theme: ThemePreference::Light,
            ui_scale: 1.25,
            auto_start_mapping: false,
            side_wheel_scroll: true,
            remember_keymap_path: true,
            last_keymap_path: Some("my_game.toml".to_string()),
            auto_switch_enabled: true,
            switch_rules: vec![SwitchRule {
                name: "Browser".to_string(),
                process: "chrome.exe".to_string(),
                title_contains: "YouTube".to_string(),
                config_path: "browser.toml".to_string(),
                enabled: true,
            }],
            onboarding_completed: true,
        };
        let serialized = toml::to_string_pretty(&app).expect("serialize app config");
        let parsed: AppConfig = toml::from_str(&serialized).expect("parse app config");
        assert_eq!(app, parsed);
        assert_eq!(
            parsed.resolve_keymap_path(None),
            PathBuf::from("my_game.toml")
        );
        assert!(parsed.switch_rules[0].matches(&ForegroundApp {
            pid: 1234,
            process_name: "Chrome.exe".to_string(),
            window_title: "Music - YouTube - Google Chrome".to_string(),
        }));
        assert!(!parsed.switch_rules[0].matches(&ForegroundApp {
            pid: 5678,
            process_name: "notepad.exe".to_string(),
            window_title: "YouTube notes".to_string(),
        }));
    }

    #[test]
    fn parses_aliases_and_shorthands() {
        assert_eq!(parse_gamepad_button("A"), Some(GamepadButton::South));
        assert_eq!(parse_gamepad_button("r2"), Some(GamepadButton::RightTrigger2));
        assert_eq!(parse_gamepad_button("dpad_up"), Some(GamepadButton::DPadUp));

        assert_eq!(
            parse_action("ctrl+shift+s").unwrap(),
            Action::Combo(vec![KeyName::Ctrl, KeyName::Shift, KeyName::Char('s')])
        );
        assert_eq!(
            parse_action("scroll:up:3").unwrap(),
            Action::Scroll {
                axis: ScrollAxis::Vertical,
                amount: -3
            }
        );
        assert_eq!(
            parse_action("text:hello").unwrap(),
            Action::Text("hello".to_string())
        );
    }

    #[test]
    fn rejects_invalid_deadzone() {
        let toml = r#"
[general]
deadzone = 1.2
"#;
        assert!(Config::from_toml_str(toml).is_err());
    }
}
