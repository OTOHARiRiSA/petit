use std::collections::HashSet;

use gilrs::{Axis, Button, EventType};

use crate::config::{Action, Config, ScrollAxis, StickBinding};
use crate::input::{InputController, Simulator};

#[derive(Default)]
struct StickState {
    x: f32,
    y: f32,
    // Digital state for StickBinding::Keys
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    // Fractional accumulators for Mouse / Scroll modes
    rem_x: f32,
    rem_y: f32,
}

pub struct Mapper<S: Simulator> {
    config: Config,
    input: InputController<S>,
    pressed_buttons: HashSet<Button>,
    left_stick: StickState,
    right_stick: StickState,
}

impl<S: Simulator> Mapper<S> {
    pub fn new(config: Config, sim: S) -> Self {
        Self {
            config,
            input: InputController::new(sim),
            pressed_buttons: HashSet::new(),
            left_stick: StickState::default(),
            right_stick: StickState::default(),
        }
    }

    pub fn handle_event(&mut self, event: EventType) {
        match event {
            EventType::ButtonPressed(button, _) => {
                // Analog triggers are handled via ButtonChanged/AxisChanged if they report analog
                // values, but digital triggers still emit ButtonPressed/ButtonReleased.
                self.set_button_state(button, true);
            }
            EventType::ButtonReleased(button, _) => {
                self.set_button_state(button, false);
            }
            EventType::ButtonChanged(button, value, _) => {
                if matches!(button, Button::LeftTrigger2 | Button::RightTrigger2) {
                    let active = value >= self.config.trigger_threshold;
                    self.set_button_state(button, active);
                }
            }
            EventType::AxisChanged(axis, value, _) => match axis {
                Axis::LeftStickX => self.left_stick.x = value,
                Axis::LeftStickY => self.left_stick.y = value,
                Axis::RightStickX => self.right_stick.x = value,
                Axis::RightStickY => self.right_stick.y = value,
                Axis::LeftZ => {
                    let active = value >= self.config.trigger_threshold;
                    self.set_button_state(Button::LeftTrigger2, active);
                }
                Axis::RightZ => {
                    let active = value >= self.config.trigger_threshold;
                    self.set_button_state(Button::RightTrigger2, active);
                }
                Axis::DPadX => {
                    self.set_button_state(Button::DPadLeft, value <= -0.5);
                    self.set_button_state(Button::DPadRight, value >= 0.5);
                }
                Axis::DPadY => {
                    self.set_button_state(Button::DPadUp, value >= 0.5);
                    self.set_button_state(Button::DPadDown, value <= -0.5);
                }
                Axis::Unknown => {}
            },
            EventType::Disconnected => {
                self.reset_all();
            }
            EventType::Connected
            | EventType::ButtonRepeated(_, _)
            | EventType::Dropped
            | EventType::ForceFeedbackEffectCompleted => {}
            _ => {}
        }
    }

    /// Periodic update called at `general.poll_rate_hz` with elapsed seconds `dt`.
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let left_binding = self.config.left_stick.clone();
        let right_binding = self.config.right_stick.clone();

        Self::update_stick(&left_binding, &mut self.left_stick, &mut self.input, dt);
        Self::update_stick(&right_binding, &mut self.right_stick, &mut self.input, dt);
    }

    /// Release all currently held keys and mouse buttons and reset stick state.
    pub fn reset_all(&mut self) {
        self.pressed_buttons.clear();
        self.left_stick = StickState::default();
        self.right_stick = StickState::default();
        self.input.release_all();
    }

    /// Hot-reload configuration safely by releasing all currently held inputs first.
    pub fn update_config(&mut self, config: Config) {
        self.reset_all();
        self.config = config;
    }

    pub fn stick_positions(&self) -> ((f32, f32), (f32, f32)) {
        (
            (self.left_stick.x, self.left_stick.y),
            (self.right_stick.x, self.right_stick.y),
        )
    }

    pub fn pressed_button_names(&self) -> Vec<String> {
        self.pressed_buttons
            .iter()
            .map(|b| crate::config::canonical_button_name(*b).to_string())
            .collect()
    }

    #[cfg(test)]
    pub fn simulator(&self) -> &S {
        self.input.simulator()
    }

    fn set_button_state(&mut self, button: Button, pressed: bool) {
        if pressed {
            if self.pressed_buttons.insert(button) {
                if let Some(action) = self.config.buttons.get(&button) {
                    self.input.press_action(action);
                }
            }
        } else if self.pressed_buttons.remove(&button) {
            if let Some(action) = self.config.buttons.get(&button) {
                self.input.release_action(action);
            }
        }
    }

    fn update_stick(
        binding: &StickBinding,
        state: &mut StickState,
        input: &mut InputController<S>,
        dt: f32,
    ) {
        match binding {
            StickBinding::None => {}
            StickBinding::Keys {
                deadzone,
                up,
                down,
                left,
                right,
            } => {
                let want_up = state.y >= *deadzone;
                let want_down = state.y <= -*deadzone;
                let want_right = state.x >= *deadzone;
                let want_left = state.x <= -*deadzone;

                sync_digital_action(input, &mut state.up, want_up, up.as_ref());
                sync_digital_action(input, &mut state.down, want_down, down.as_ref());
                sync_digital_action(input, &mut state.left, want_left, left.as_ref());
                sync_digital_action(input, &mut state.right, want_right, right.as_ref());
            }
            StickBinding::Mouse {
                deadzone,
                sensitivity,
                curve,
                invert_x,
                invert_y,
            } => {
                let (nx, ny) = apply_radial_deadzone(state.x, state.y, *deadzone, *curve);
                if nx == 0.0 && ny == 0.0 {
                    state.rem_x = 0.0;
                    state.rem_y = 0.0;
                    return;
                }

                // gilrs Y axis is +1.0 up, -1.0 down; screen Y is +1 down, -1 up.
                let sx = if *invert_x { -nx } else { nx };
                let sy = if *invert_y { ny } else { -ny };

                state.rem_x += sx * (*sensitivity) * dt;
                state.rem_y += sy * (*sensitivity) * dt;

                let dx = state.rem_x.trunc() as i32;
                let dy = state.rem_y.trunc() as i32;
                state.rem_x -= dx as f32;
                state.rem_y -= dy as f32;

                if dx != 0 || dy != 0 {
                    input.move_mouse_rel(dx, dy);
                }
            }
            StickBinding::Scroll {
                deadzone,
                speed,
                invert_x,
                invert_y,
            } => {
                let (nx, ny) = apply_radial_deadzone(state.x, state.y, *deadzone, 1.0);
                if nx == 0.0 && ny == 0.0 {
                    state.rem_x = 0.0;
                    state.rem_y = 0.0;
                    return;
                }

                // In enigo, positive vertical scroll scrolls down; stick up (+Y) should scroll up (-).
                let sx = if *invert_x { -nx } else { nx };
                let sy = if *invert_y { ny } else { -ny };

                state.rem_x += sx * (*speed) * dt;
                state.rem_y += sy * (*speed) * dt;

                let dx = state.rem_x.trunc() as i32;
                let dy = state.rem_y.trunc() as i32;
                state.rem_x -= dx as f32;
                state.rem_y -= dy as f32;

                if dy != 0 {
                    input.scroll(ScrollAxis::Vertical, dy);
                }
                if dx != 0 {
                    input.scroll(ScrollAxis::Horizontal, dx);
                }
            }
        }
    }
}

fn sync_digital_action<S: Simulator>(
    input: &mut InputController<S>,
    current: &mut bool,
    desired: bool,
    action: Option<&Action>,
) {
    if *current == desired {
        return;
    }
    *current = desired;
    if let Some(act) = action {
        if desired {
            input.press_action(act);
        } else {
            input.release_action(act);
        }
    }
}

/// Applies circular deadzone, rescales magnitude smoothly from [deadzone, 1.0] to [0.0, 1.0],
/// and applies a power response curve.
fn apply_radial_deadzone(x: f32, y: f32, deadzone: f32, curve: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag <= deadzone || mag == 0.0 {
        return (0.0, 0.0);
    }
    let clamped = mag.min(1.0);
    let rescaled = ((clamped - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0);
    let curved = rescaled.powf(curve);
    let scale = curved / mag;
    (x * scale, y * scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{KeyName, MouseBtn};

    #[derive(Debug, PartialEq, Eq)]
    enum RecordedEvent {
        Key(KeyName, bool),
        MouseBtn(MouseBtn, bool),
        MouseMove(i32, i32),
        Scroll(ScrollAxis, i32),
        Text(String),
    }

    #[derive(Default)]
    struct MockSim {
        events: Vec<RecordedEvent>,
    }

    impl Simulator for MockSim {
        fn key(&mut self, key: KeyName, pressed: bool) {
            self.events.push(RecordedEvent::Key(key, pressed));
        }

        fn mouse_button(&mut self, button: MouseBtn, pressed: bool) {
            self.events.push(RecordedEvent::MouseBtn(button, pressed));
        }

        fn move_mouse_rel(&mut self, dx: i32, dy: i32) {
            self.events.push(RecordedEvent::MouseMove(dx, dy));
        }

        fn scroll(&mut self, axis: ScrollAxis, amount: i32) {
            self.events.push(RecordedEvent::Scroll(axis, amount));
        }

        fn text(&mut self, text: &str) {
            self.events.push(RecordedEvent::Text(text.to_string()));
        }
    }

    fn dummy_code() -> gilrs::ev::Code {
        Button::South.to_nec().unwrap()
    }

    #[test]
    fn button_and_combo_mapping() {
        let cfg = Config::from_toml_str(
            r#"
[buttons]
South = "key:space"
Select = "combo:alt+tab"
RightTrigger2 = "mouse:left"
"#,
        )
        .unwrap();

        let mut mapper = Mapper::new(cfg, MockSim::default());
        let code = dummy_code();

        mapper.handle_event(EventType::ButtonPressed(Button::South, code));
        mapper.handle_event(EventType::ButtonReleased(Button::South, code));
        mapper.handle_event(EventType::ButtonPressed(Button::Select, code));
        mapper.handle_event(EventType::ButtonReleased(Button::Select, code));
        mapper.handle_event(EventType::ButtonChanged(Button::RightTrigger2, 0.8, code));
        mapper.handle_event(EventType::ButtonChanged(Button::RightTrigger2, 0.0, code));

        assert_eq!(
            mapper.simulator().events,
            vec![
                RecordedEvent::Key(KeyName::Space, true),
                RecordedEvent::Key(KeyName::Space, false),
                RecordedEvent::Key(KeyName::Alt, true),
                RecordedEvent::Key(KeyName::Tab, true),
                RecordedEvent::Key(KeyName::Tab, false),
                RecordedEvent::Key(KeyName::Alt, false),
                RecordedEvent::MouseBtn(MouseBtn::Left, true),
                RecordedEvent::MouseBtn(MouseBtn::Left, false),
            ]
        );
    }

    #[test]
    fn left_stick_keys_and_right_stick_mouse() {
        let cfg = Config::from_toml_str(
            r#"
[left_stick]
mode = "keys"
deadzone = 0.2
up = "w"
down = "s"
left = "a"
right = "d"

[right_stick]
mode = "mouse"
deadzone = 0.1
sensitivity = 100.0
curve = 1.0
"#,
        )
        .unwrap();

        let mut mapper = Mapper::new(cfg, MockSim::default());
        let code = dummy_code();

        mapper.handle_event(EventType::AxisChanged(Axis::LeftStickY, 0.8, code));
        mapper.handle_event(EventType::AxisChanged(Axis::RightStickX, 1.0, code));
        mapper.tick(0.05); // 100 * 0.05 = +5 px
        mapper.handle_event(EventType::Disconnected);

        assert_eq!(
            mapper.simulator().events,
            vec![
                RecordedEvent::Key(KeyName::Char('w'), true),
                RecordedEvent::MouseMove(5, 0),
                // Disconnected releases held 'w'
                RecordedEvent::Key(KeyName::Char('w'), false),
            ]
        );
    }
}
