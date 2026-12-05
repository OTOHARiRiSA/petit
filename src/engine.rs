use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use gilrs::{Event, EventType, Gilrs};

use crate::config::{BuiltinProfile, Config, SwitchRule};
use crate::foreground::{self, ForegroundApp};
use crate::input::EnigoSimulator;
use crate::mapper::Mapper;

const MAX_RECENT_EVENTS: usize = 30;
const FOREGROUND_POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone)]
pub struct GamepadInfo {
    pub index: usize,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineStatus {
    pub enabled: bool,
    pub gamepads: Vec<GamepadInfo>,
    pub left_stick: (f32, f32),
    pub right_stick: (f32, f32),
    pub pressed_buttons: Vec<String>,
    pub last_event: Option<String>,
    pub recent_events: VecDeque<String>,
    pub error: Option<String>,
    /// Currently focused OS window (updated every ~200ms).
    pub foreground_app: Option<ForegroundApp>,
    /// Most recent non-petit foreground app (useful for filling in new rules).
    pub last_external_app: Option<ForegroundApp>,
    /// Currently active profile label (None = base/default keymap, Some = matched rule label).
    pub active_switch_profile: Option<String>,
    /// Non-fatal error from loading a fast-switch profile file.
    pub switch_error: Option<String>,
}

pub enum EngineCommand {
    SetEnabled(bool),
    ReloadConfig(Config),
    UpdateSwitchRules {
        enabled: bool,
        rules: Vec<SwitchRule>,
    },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveSlot {
    Default,
    Builtin(BuiltinProfile),
    RulePath(PathBuf),
}

pub struct MapperEngine {
    tx: Sender<EngineCommand>,
    status: Arc<Mutex<EngineStatus>>,
    handle: Option<JoinHandle<()>>,
}

impl MapperEngine {
    pub fn start(
        initial_config: Config,
        start_enabled: bool,
        auto_switch_enabled: bool,
        switch_rules: Vec<SwitchRule>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(EngineStatus {
            enabled: start_enabled,
            ..Default::default()
        }));
        let status_bg = Arc::clone(&status);

        let handle = thread::spawn(move || {
            let mut gilrs = match Gilrs::new() {
                Ok(g) => g,
                Err(e) => {
                    if let Ok(mut st) = status_bg.lock() {
                        st.error = Some(format!("Failed to initialize gilrs: {e}"));
                    }
                    return;
                }
            };

            let sim = match EnigoSimulator::new() {
                Ok(s) => s,
                Err(e) => {
                    if let Ok(mut st) = status_bg.lock() {
                        st.error = Some(e);
                    }
                    return;
                }
            };

            let mut enabled = start_enabled;
            let mut default_config = initial_config.clone();
            let mut poll_rate_hz = initial_config.general.poll_rate_hz;
            let mut gamepad_index = initial_config.general.gamepad_index;
            let mut log_events = initial_config.general.log_events;
            let mut mapper = Mapper::new(initial_config, sim);

            let mut switch_enabled = auto_switch_enabled;
            let mut switch_suspended = false;
            let mut rules = switch_rules;
            let mut active_slot = ActiveSlot::Default;
            let mut profile_cache: HashMap<PathBuf, (Option<SystemTime>, Config)> = HashMap::new();

            refresh_gamepads(&gilrs, &status_bg);

            let mut last_tick = Instant::now();
            let mut last_gamepad_refresh = Instant::now();
            let mut last_fg_poll = Instant::now() - FOREGROUND_POLL_INTERVAL;

            loop {
                // Handle commands from GUI / TUI
                let mut force_switch_eval = false;
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        EngineCommand::SetEnabled(new_enabled) => {
                            if enabled != new_enabled {
                                enabled = new_enabled;
                                if !enabled {
                                    mapper.reset_all();
                                }
                                if let Ok(mut st) = status_bg.lock() {
                                    st.enabled = enabled;
                                }
                            }
                        }
                        EngineCommand::ReloadConfig(new_cfg) => {
                            default_config = new_cfg.clone();
                            if active_slot == ActiveSlot::Default {
                                poll_rate_hz = new_cfg.general.poll_rate_hz;
                                gamepad_index = new_cfg.general.gamepad_index;
                                log_events = new_cfg.general.log_events;
                                mapper.update_config(new_cfg);
                            }
                        }
                        EngineCommand::UpdateSwitchRules {
                            enabled: new_sw_enabled,
                            rules: new_rules,
                        } => {
                            switch_enabled = new_sw_enabled;
                            rules = new_rules;
                            profile_cache.clear();
                            force_switch_eval = true;
                        }
                        EngineCommand::Shutdown => {
                            mapper.reset_all();
                            return;
                        }
                    }
                }

                // Foreground window detection & Mode Fast Switch
                if force_switch_eval || last_fg_poll.elapsed() >= FOREGROUND_POLL_INTERVAL {
                    last_fg_poll = Instant::now();
                    let self_pid = std::process::id();
                    let fg = foreground::get_foreground_app();
                    let is_self = fg
                        .as_ref()
                        .is_some_and(|a| a.pid == self_pid || is_self_process(&a.process_name));

                    if let Ok(mut st) = status_bg.lock() {
                        st.foreground_app = fg.clone();
                        if !is_self {
                            if let Some(ref ext) = fg {
                                st.last_external_app = Some(ext.clone());
                            }
                        }
                    }

                    if !switch_enabled {
                        if active_slot != ActiveSlot::Default {
                            active_slot = ActiveSlot::Default;
                            switch_suspended = false;
                            poll_rate_hz = default_config.general.poll_rate_hz;
                            gamepad_index = default_config.general.gamepad_index;
                            log_events = default_config.general.log_events;
                            mapper.update_config(default_config.clone());
                            if let Ok(mut st) = status_bg.lock() {
                                st.active_switch_profile = None;
                                st.switch_error = None;
                                push_event(&mut st, "[switch] Auto-switch disabled -> Default");
                            }
                        }
                    } else if !is_self {
                        let matched_rule = fg
                            .as_ref()
                            .and_then(|app| rules.iter().find(|r| r.matches(app)));

                        match matched_rule {
                            Some(rule) => {
                                if let Some(builtin) = BuiltinProfile::parse_token(&rule.config_path)
                                {
                                    let desired_slot = ActiveSlot::Builtin(builtin);
                                    if active_slot != desired_slot {
                                        active_slot = desired_slot;
                                        match builtin {
                                            BuiltinProfile::Disabled => {
                                                switch_suspended = true;
                                                mapper.reset_all();
                                            }
                                            BuiltinProfile::Desktop
                                            | BuiltinProfile::Navigation => {
                                                switch_suspended = false;
                                                if let Ok(cfg) =
                                                    Config::try_from_raw(builtin.raw_config())
                                                {
                                                    poll_rate_hz = cfg.general.poll_rate_hz;
                                                    gamepad_index = cfg.general.gamepad_index;
                                                    log_events = cfg.general.log_events;
                                                    mapper.update_config(cfg);
                                                }
                                            }
                                        }
                                        let label = format!(
                                            "{} ({})",
                                            rule.display_label(),
                                            builtin.token()
                                        );
                                        if let Ok(mut st) = status_bg.lock() {
                                            st.active_switch_profile = Some(label.clone());
                                            st.switch_error = None;
                                            push_event(&mut st, &format!("[switch] -> {label}"));
                                        }
                                    }
                                } else {
                                    let target_path = PathBuf::from(rule.config_path.trim());
                                    let desired_slot = ActiveSlot::RulePath(target_path.clone());
                                    if active_slot != desired_slot {
                                        match load_cached_profile(&target_path, &mut profile_cache)
                                        {
                                            Ok(cfg) => {
                                                switch_suspended = false;
                                                poll_rate_hz = cfg.general.poll_rate_hz;
                                                gamepad_index = cfg.general.gamepad_index;
                                                log_events = cfg.general.log_events;
                                                mapper.update_config(cfg);
                                                active_slot = desired_slot;
                                                let label = format!(
                                                    "{} ({})",
                                                    rule.display_label(),
                                                    target_path.display()
                                                );
                                                if let Ok(mut st) = status_bg.lock() {
                                                    st.active_switch_profile = Some(label.clone());
                                                    st.switch_error = None;
                                                    push_event(
                                                        &mut st,
                                                        &format!("[switch] -> {label}"),
                                                    );
                                                }
                                            }
                                            Err(err) => {
                                                if let Ok(mut st) = status_bg.lock() {
                                                    st.switch_error = Some(err);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            None => {
                                if active_slot != ActiveSlot::Default {
                                    active_slot = ActiveSlot::Default;
                                    switch_suspended = false;
                                    poll_rate_hz = default_config.general.poll_rate_hz;
                                    gamepad_index = default_config.general.gamepad_index;
                                    log_events = default_config.general.log_events;
                                    mapper.update_config(default_config.clone());
                                    if let Ok(mut st) = status_bg.lock() {
                                        st.active_switch_profile = None;
                                        st.switch_error = None;
                                        push_event(&mut st, "[switch] -> Default");
                                    }
                                }
                            }
                        }
                    }
                }

                // Drain gamepad events
                let mut saw_topology_change = false;
                while let Some(Event { id, event, .. }) = gilrs.next_event() {
                    let idx = usize::from(id);
                    if matches!(event, EventType::Connected | EventType::Disconnected) {
                        saw_topology_change = true;
                    }

                    if let Some(target_idx) = gamepad_index {
                        if idx != target_idx {
                            continue;
                        }
                    }

                    if log_events {
                        println!("[gamepad {idx}] {event:?}");
                    }

                    if !matches!(event, EventType::Dropped) {
                        let summary = format!("[#{idx}] {event:?}");
                        if let Ok(mut st) = status_bg.lock() {
                            st.last_event = Some(summary.clone());
                            push_event(&mut st, &summary);
                        }
                    }

                    let mapping_active = enabled && !switch_suspended;
                    if mapping_active {
                        mapper.handle_event(event);
                    } else if matches!(event, EventType::Disconnected) {
                        mapper.reset_all();
                    }
                }

                if saw_topology_change || last_gamepad_refresh.elapsed() >= Duration::from_secs(2) {
                    refresh_gamepads(&gilrs, &status_bg);
                    last_gamepad_refresh = Instant::now();
                }

                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32();
                last_tick = now;

                if enabled && !switch_suspended {
                    mapper.tick(dt);
                }

                // Publish live telemetry snapshot
                let (ls, rs) = mapper.stick_positions();
                let pressed = mapper.pressed_button_names();
                if let Ok(mut st) = status_bg.lock() {
                    st.left_stick = ls;
                    st.right_stick = rs;
                    st.pressed_buttons = pressed;
                }

                let tick_duration = Duration::from_secs_f64(1.0 / f64::from(poll_rate_hz.max(1)));
                let elapsed = Instant::now().duration_since(now);
                if let Some(remaining) = tick_duration.checked_sub(elapsed) {
                    thread::sleep(remaining);
                }
            }
        });

        Self {
            tx,
            status,
            handle: Some(handle),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(EngineCommand::SetEnabled(enabled));
    }

    pub fn reload_config(&self, config: Config) {
        let _ = self.tx.send(EngineCommand::ReloadConfig(config));
    }

    pub fn update_switch_rules(&self, enabled: bool, rules: Vec<SwitchRule>) {
        let _ = self.tx.send(EngineCommand::UpdateSwitchRules { enabled, rules });
    }

    pub fn snapshot(&self) -> EngineStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MapperEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn push_event(st: &mut EngineStatus, line: &str) {
    if st.recent_events.len() >= MAX_RECENT_EVENTS {
        st.recent_events.pop_front();
    }
    st.recent_events.push_back(line.to_string());
}

fn is_self_process(proc_name: &str) -> bool {
    let lower = proc_name.to_ascii_lowercase();
    lower == "petit.exe" || lower == "petit"
}

fn load_cached_profile(
    path: &Path,
    cache: &mut HashMap<PathBuf, (Option<SystemTime>, Config)>,
) -> Result<Config, String> {
    let mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok());
    if let Some((cached_mtime, cached_cfg)) = cache.get(path) {
        if *cached_mtime == mtime && mtime.is_some() {
            return Ok(cached_cfg.clone());
        }
    }
    let cfg = Config::from_file(path).map_err(|e| e.to_string())?;
    cache.insert(path.to_path_buf(), (mtime, cfg.clone()));
    Ok(cfg)
}

fn refresh_gamepads(gilrs: &Gilrs, status: &Arc<Mutex<EngineStatus>>) {
    let list: Vec<GamepadInfo> = gilrs
        .gamepads()
        .map(|(id, gp)| GamepadInfo {
            index: usize::from(id),
            name: gp.name().to_string(),
            connected: gp.is_connected(),
        })
        .collect();
    if let Ok(mut st) = status.lock() {
        st.gamepads = list;
    }
}
