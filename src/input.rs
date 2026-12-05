use std::collections::HashMap;

use enigo::{
    Axis as EnigoAxis, Button as EnigoButton, Coordinate, Direction, Enigo, Key, Keyboard, Mouse,
    Settings,
};

use crate::config::{Action, KeyName, MouseBtn, ScrollAxis};

/// Abstraction over OS input injection so the mapper logic can be unit-tested without
/// generating real OS keyboard/mouse events.
pub trait Simulator {
    fn key(&mut self, key: KeyName, pressed: bool);
    fn mouse_button(&mut self, button: MouseBtn, pressed: bool);
    fn move_mouse_rel(&mut self, dx: i32, dy: i32);
    fn scroll(&mut self, axis: ScrollAxis, amount: i32);
    fn text(&mut self, text: &str);
}

pub struct EnigoSimulator {
    enigo: Enigo,
}

impl EnigoSimulator {
    pub fn new() -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| format!("Failed to initialize input simulator (enigo): {e}"))?;
        Ok(Self { enigo })
    }
}

impl Simulator for EnigoSimulator {
    fn key(&mut self, key: KeyName, pressed: bool) {
        let dir = if pressed {
            Direction::Press
        } else {
            Direction::Release
        };
        if let Err(e) = self.enigo.key(to_enigo_key(key), dir) {
            eprintln!("[padmapper] key error ({key:?}, {dir:?}): {e}");
        }
    }

    fn mouse_button(&mut self, button: MouseBtn, pressed: bool) {
        let dir = if pressed {
            Direction::Press
        } else {
            Direction::Release
        };
        if let Err(e) = self.enigo.button(to_enigo_button(button), dir) {
            eprintln!("[padmapper] mouse button error ({button:?}, {dir:?}): {e}");
        }
    }

    fn move_mouse_rel(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        if let Err(e) = self.enigo.move_mouse(dx, dy, Coordinate::Rel) {
            eprintln!("[padmapper] mouse move error ({dx}, {dy}): {e}");
        }
    }

    fn scroll(&mut self, axis: ScrollAxis, amount: i32) {
        if amount == 0 {
            return;
        }
        let enigo_axis = match axis {
            ScrollAxis::Vertical => EnigoAxis::Vertical,
            ScrollAxis::Horizontal => EnigoAxis::Horizontal,
        };
        if let Err(e) = self.enigo.scroll(amount, enigo_axis) {
            eprintln!("[padmapper] scroll error ({axis:?}, {amount}): {e}");
        }
    }

    fn text(&mut self, text: &str) {
        if let Err(e) = self.enigo.text(text) {
            eprintln!("[padmapper] text input error: {e}");
        }
    }
}

/// Reference-counted wrapper around a `Simulator` that prevents duplicate key presses
/// and guarantees all held keys/buttons can be released cleanly on disconnect or exit.
pub struct InputController<S: Simulator> {
    sim: S,
    held_keys: HashMap<KeyName, usize>,
    held_buttons: HashMap<MouseBtn, usize>,
}

impl<S: Simulator> InputController<S> {
    pub fn new(sim: S) -> Self {
        Self {
            sim,
            held_keys: HashMap::new(),
            held_buttons: HashMap::new(),
        }
    }

    pub fn press_action(&mut self, action: &Action) {
        match action {
            Action::Key(k) => self.press_key(*k),
            Action::Combo(keys) => {
                for &k in keys {
                    self.press_key(k);
                }
            }
            Action::MouseButton(b) => self.press_mouse(*b),
            Action::Scroll { axis, amount } => self.sim.scroll(*axis, *amount),
            Action::Text(t) => self.sim.text(t),
        }
    }

    pub fn release_action(&mut self, action: &Action) {
        match action {
            Action::Key(k) => self.release_key(*k),
            Action::Combo(keys) => {
                // Release in reverse order (keys before modifiers)
                for &k in keys.iter().rev() {
                    self.release_key(k);
                }
            }
            Action::MouseButton(b) => self.release_mouse(*b),
            Action::Scroll { .. } | Action::Text(_) => {}
        }
    }

    pub fn move_mouse_rel(&mut self, dx: i32, dy: i32) {
        self.sim.move_mouse_rel(dx, dy);
    }

    pub fn scroll(&mut self, axis: ScrollAxis, amount: i32) {
        self.sim.scroll(axis, amount);
    }

    pub fn release_all(&mut self) {
        let keys: Vec<KeyName> = self.held_keys.drain().map(|(k, _)| k).collect();
        for k in keys {
            self.sim.key(k, false);
        }
        let buttons: Vec<MouseBtn> = self.held_buttons.drain().map(|(b, _)| b).collect();
        for b in buttons {
            self.sim.mouse_button(b, false);
        }
    }

    #[cfg(test)]
    pub fn simulator(&self) -> &S {
        &self.sim
    }

    fn press_key(&mut self, key: KeyName) {
        let count = self.held_keys.entry(key).or_insert(0);
        if *count == 0 {
            self.sim.key(key, true);
        }
        *count += 1;
    }

    fn release_key(&mut self, key: KeyName) {
        if let Some(count) = self.held_keys.get_mut(&key) {
            if *count <= 1 {
                self.held_keys.remove(&key);
                self.sim.key(key, false);
            } else {
                *count -= 1;
            }
        }
    }

    fn press_mouse(&mut self, button: MouseBtn) {
        let count = self.held_buttons.entry(button).or_insert(0);
        if *count == 0 {
            self.sim.mouse_button(button, true);
        }
        *count += 1;
    }

    fn release_mouse(&mut self, button: MouseBtn) {
        if let Some(count) = self.held_buttons.get_mut(&button) {
            if *count <= 1 {
                self.held_buttons.remove(&button);
                self.sim.mouse_button(button, false);
            } else {
                *count -= 1;
            }
        }
    }
}

impl<S: Simulator> Drop for InputController<S> {
    fn drop(&mut self) {
        self.release_all();
    }
}

fn to_enigo_button(btn: MouseBtn) -> EnigoButton {
    match btn {
        MouseBtn::Left => EnigoButton::Left,
        MouseBtn::Right => EnigoButton::Right,
        MouseBtn::Middle => EnigoButton::Middle,
        MouseBtn::Back => EnigoButton::Back,
        MouseBtn::Forward => EnigoButton::Forward,
    }
}

fn to_enigo_key(key: KeyName) -> Key {
    match key {
        #[cfg(target_os = "windows")]
        KeyName::Char(c) => match c.to_ascii_lowercase() {
            'a' => Key::A,
            'b' => Key::B,
            'c' => Key::C,
            'd' => Key::D,
            'e' => Key::E,
            'f' => Key::F,
            'g' => Key::G,
            'h' => Key::H,
            'i' => Key::I,
            'j' => Key::J,
            'k' => Key::K,
            'l' => Key::L,
            'm' => Key::M,
            'n' => Key::N,
            'o' => Key::O,
            'p' => Key::P,
            'q' => Key::Q,
            'r' => Key::R,
            's' => Key::S,
            't' => Key::T,
            'u' => Key::U,
            'v' => Key::V,
            'w' => Key::W,
            'x' => Key::X,
            'y' => Key::Y,
            'z' => Key::Z,
            other => Key::Unicode(other),
        },
        #[cfg(not(target_os = "windows"))]
        KeyName::Char(c) => Key::Unicode(c),

        #[cfg(target_os = "windows")]
        KeyName::Digit(d) => match d {
            0 => Key::Num0,
            1 => Key::Num1,
            2 => Key::Num2,
            3 => Key::Num3,
            4 => Key::Num4,
            5 => Key::Num5,
            6 => Key::Num6,
            7 => Key::Num7,
            8 => Key::Num8,
            9 => Key::Num9,
            _ => Key::Unicode(char::from(b'0' + (d % 10))),
        },
        #[cfg(not(target_os = "windows"))]
        KeyName::Digit(d) => Key::Unicode(char::from(b'0' + (d % 10))),

        KeyName::F(n) => match n {
            1 => Key::F1,
            2 => Key::F2,
            3 => Key::F3,
            4 => Key::F4,
            5 => Key::F5,
            6 => Key::F6,
            7 => Key::F7,
            8 => Key::F8,
            9 => Key::F9,
            10 => Key::F10,
            11 => Key::F11,
            12 => Key::F12,
            13 => Key::F13,
            14 => Key::F14,
            15 => Key::F15,
            16 => Key::F16,
            17 => Key::F17,
            18 => Key::F18,
            19 => Key::F19,
            _ => Key::F20,
        },
        KeyName::Enter => Key::Return,
        KeyName::Tab => Key::Tab,
        KeyName::Space => Key::Space,
        KeyName::Backspace => Key::Backspace,
        KeyName::Escape => Key::Escape,
        KeyName::Delete => Key::Delete,
        #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
        KeyName::Insert => Key::Insert,
        #[cfg(target_os = "macos")]
        KeyName::Insert => Key::Help,
        KeyName::Home => Key::Home,
        KeyName::End => Key::End,
        KeyName::PageUp => Key::PageUp,
        KeyName::PageDown => Key::PageDown,
        KeyName::Up => Key::UpArrow,
        KeyName::Down => Key::DownArrow,
        KeyName::Left => Key::LeftArrow,
        KeyName::Right => Key::RightArrow,
        KeyName::Shift => Key::Shift,
        KeyName::LShift => Key::LShift,
        KeyName::RShift => Key::RShift,
        KeyName::Ctrl => Key::Control,
        KeyName::LCtrl => Key::LControl,
        KeyName::RCtrl => Key::RControl,
        KeyName::Alt => Key::Alt,
        KeyName::Meta => Key::Meta,
        KeyName::CapsLock => Key::CapsLock,
        KeyName::VolumeUp => Key::VolumeUp,
        KeyName::VolumeDown => Key::VolumeDown,
        KeyName::VolumeMute => Key::VolumeMute,
        KeyName::MediaPlayPause => Key::MediaPlayPause,
        KeyName::MediaNext => Key::MediaNextTrack,
        KeyName::MediaPrev => Key::MediaPrevTrack,
        #[cfg(any(target_os = "windows", all(unix, not(target_os = "macos"))))]
        KeyName::PrintScreen => Key::PrintScr,
        #[cfg(target_os = "macos")]
        KeyName::PrintScreen => Key::F13,
    }
}
