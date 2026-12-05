use std::collections::VecDeque;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use gilrs::{Event, EventType, Gilrs};

use crate::config::Config;
use crate::input::EnigoSimulator;
use crate::mapper::Mapper;

const MAX_RECENT_EVENTS: usize = 30;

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
}

pub enum EngineCommand {
    SetEnabled(bool),
    ReloadConfig(Config),
    Shutdown,
}

pub struct MapperEngine {
    tx: Sender<EngineCommand>,
    status: Arc<Mutex<EngineStatus>>,
    handle: Option<JoinHandle<()>>,
}

impl MapperEngine {
    pub fn start(initial_config: Config, start_enabled: bool) -> Self {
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
            let mut poll_rate_hz = initial_config.general.poll_rate_hz;
            let mut gamepad_index = initial_config.general.gamepad_index;
            let mut log_events = initial_config.general.log_events;
            let mut mapper = Mapper::new(initial_config, sim);

            refresh_gamepads(&gilrs, &status_bg);

            let mut last_tick = Instant::now();
            let mut last_gamepad_refresh = Instant::now();

            loop {
                // Handle commands from GUI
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
                            poll_rate_hz = new_cfg.general.poll_rate_hz;
                            gamepad_index = new_cfg.general.gamepad_index;
                            log_events = new_cfg.general.log_events;
                            mapper.update_config(new_cfg);
                        }
                        EngineCommand::Shutdown => {
                            mapper.reset_all();
                            return;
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

                    // Record readable event for GUI monitor (skip noisy Dropped)
                    if !matches!(event, EventType::Dropped) {
                        let summary = format!("[#{idx}] {event:?}");
                        if let Ok(mut st) = status_bg.lock() {
                            st.last_event = Some(summary.clone());
                            if st.recent_events.len() >= MAX_RECENT_EVENTS {
                                st.recent_events.pop_front();
                            }
                            st.recent_events.push_back(summary);
                        }
                    }

                    if enabled {
                        mapper.handle_event(event);
                    } else {
                        // Still track live stick/button preview without emitting OS input?
                        // Keep sticks/buttons cleanly reset while paused.
                        if matches!(event, EventType::Disconnected) {
                            mapper.reset_all();
                        }
                    }
                }

                if saw_topology_change || last_gamepad_refresh.elapsed() >= Duration::from_secs(2) {
                    refresh_gamepads(&gilrs, &status_bg);
                    last_gamepad_refresh = Instant::now();
                }

                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32();
                last_tick = now;

                if enabled {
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
