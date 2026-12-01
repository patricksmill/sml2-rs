//! Controller host on every platform, read through SDL3 alone. SDL knows the
//! layouts of Xbox, PlayStation and Switch controllers (the Pro Controller
//! through hidapi) and the virtual controllers Steam Input hands a game.
use crate::input::{Button, InputState, PadButton, StickAxis};
use sdl3::gamepad::{Axis, Button as SdlButton, Gamepad};
use sdl3::joystick::JoystickId;
use sdl3::GamepadSubsystem;

const BUTTONS: [(SdlButton, PadButton); 14] = [
    (SdlButton::South, PadButton::South),
    (SdlButton::East, PadButton::East),
    (SdlButton::West, PadButton::West),
    (SdlButton::North, PadButton::North),
    (SdlButton::DPadUp, PadButton::Up),
    (SdlButton::DPadDown, PadButton::Down),
    (SdlButton::DPadLeft, PadButton::Left),
    (SdlButton::DPadRight, PadButton::Right),
    (SdlButton::Start, PadButton::Start),
    (SdlButton::Back, PadButton::Select),
    (SdlButton::LeftStick, PadButton::LeftThumb),
    (SdlButton::RightStick, PadButton::RightThumb),
    (SdlButton::LeftShoulder, PadButton::LeftShoulder),
    (SdlButton::RightShoulder, PadButton::RightShoulder),
];

pub struct Controllers {
    sdl: Option<(sdl3::Sdl, GamepadSubsystem)>,
    pad: Option<Gamepad>,
    x: StickAxis,
    y: StickAxis,
    pub error: Option<String>,
}

/// The saved preference: the controller's GUID as hex, as gilrs saved it.
fn identity(subsystem: &GamepadSubsystem, id: JoystickId) -> String {
    let guid = subsystem.guid_for_id(id);
    guid.raw.data.iter().map(|b| format!("{b:02x}")).collect()
}

impl Controllers {
    /// Construct a host without opening controller devices.
    pub fn disconnected() -> Self {
        Self {
            sdl: None,
            pad: None,
            x: StickAxis::default(),
            y: StickAxis::default(),
            error: None,
        }
    }

    pub fn new() -> Self {
        // The window is eframe's; read controllers whatever has focus and
        // let the app decide what to do with them.
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let mut host = Self::disconnected();
        match sdl3::init().and_then(|sdl| sdl.gamepad().map(|pads| (sdl, pads))) {
            Ok(sdl) => host.sdl = Some(sdl),
            Err(e) => host.error = Some(format!("Controller input unavailable: {e}")),
        }
        host
    }

    pub fn name(&self) -> String {
        self.pad
            .as_ref()
            .and_then(Gamepad::name)
            .unwrap_or_else(|| "No controller connected".into())
    }

    fn ids(&self) -> Vec<JoystickId> {
        self.sdl
            .as_ref()
            .and_then(|(_, s)| s.gamepads().ok())
            .unwrap_or_default()
    }

    fn selected(&self) -> Option<JoystickId> {
        self.pad
            .as_ref()
            .filter(|pad| pad.connected())
            .and_then(|pad| pad.id().ok())
    }

    fn select(&mut self, id: Option<JoystickId>, input: &mut InputState) {
        input.disconnect_controller();
        self.x = StickAxis::default();
        self.y = StickAxis::default();
        self.pad = None;
        let (Some(id), Some((_, subsystem))) = (id, &self.sdl) else {
            return;
        };
        match subsystem.open(id) {
            Ok(pad) => self.pad = Some(pad),
            Err(e) => self.error = Some(format!("Controller could not be opened: {e}")),
        }
    }

    pub fn cycle(&mut self, input: &mut InputState) -> Option<String> {
        let ids = self.ids();
        if ids.is_empty() {
            return None;
        }
        let next = self
            .selected()
            .and_then(|id| ids.iter().position(|x| *x == id))
            .map_or(0, |i| (i + 1) % ids.len());
        self.select(Some(ids[next]), input);
        let (_, subsystem) = self.sdl.as_ref()?;
        Some(identity(subsystem, ids[next]))
    }

    pub fn poll(
        &mut self,
        input: &mut InputState,
        preference: Option<&str>,
        dead_zone: f32,
    ) -> bool {
        let Some((_, subsystem)) = &self.sdl else {
            return false;
        };
        subsystem.update();
        let ids = self.ids();
        let (_, subsystem) = self.sdl.as_ref().unwrap();
        let preferred = ids
            .iter()
            .copied()
            .find(|id| Some(identity(subsystem, *id).as_str()) == preference);
        let current = self.selected();
        let wanted = preferred.or(current).or_else(|| ids.first().copied());
        let disconnected = self.pad.is_some() && current.is_none();
        if wanted != current {
            self.select(wanted, input);
        }
        let Some(pad) = &self.pad else {
            return disconnected;
        };
        use PadButton::*;
        for (native, mapped) in BUTTONS {
            input.event(Button::Pad(mapped), pad.button(native));
        }
        let pulled = |axis| pad.axis(axis) > i16::MAX / 2;
        input.event(Button::Pad(LeftTrigger), pulled(Axis::TriggerLeft));
        input.event(Button::Pad(RightTrigger), pulled(Axis::TriggerRight));
        let lean = |axis| (pad.axis(axis) as f32 / i16::MAX as f32).clamp(-1.0, 1.0);
        // SDL's y grows downward; StickAxis expects up positive, as gilrs gave.
        let x = self.x.update(lean(Axis::LeftX), dead_zone);
        let y = self.y.update(-lean(Axis::LeftY), dead_zone);
        for (button, down) in [
            (StickLeft, x < 0),
            (StickRight, x > 0),
            (StickUp, y > 0),
            (StickDown, y < 0),
        ] {
            input.event(Button::Pad(button), down);
        }
        disconnected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_host_reads_nothing() {
        let mut host = Controllers::disconnected();
        let mut input = InputState::default();
        assert!(!host.poll(&mut input, Some("00"), 0.2));
        assert!(host.cycle(&mut input).is_none());
        assert_eq!(host.name(), "No controller connected");
    }

    #[test]
    fn sdl_starts_without_a_window() {
        // No pads on CI; SDL must still start its gamepad subsystem headless.
        let mut host = Controllers::new();
        let mut input = InputState::default();
        host.poll(&mut input, None, 0.2);
    }
}
