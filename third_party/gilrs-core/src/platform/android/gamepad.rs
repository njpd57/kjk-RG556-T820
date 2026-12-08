use super::input::{self, Input, Motion};
use super::FfDevice;
use crate::{AxisInfo, Event, EventType, PlatformError, PowerInfo};
use uuid::Uuid;

use std::collections::VecDeque;
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::time::Duration;

/// `android.view.KeyEvent`'s codes.
mod keycode {
    pub const DPAD_UP: i32 = 19;
    pub const DPAD_DOWN: i32 = 20;
    pub const DPAD_LEFT: i32 = 21;
    pub const DPAD_RIGHT: i32 = 22;
    pub const DPAD_CENTER: i32 = 23;
    pub const BUTTON_A: i32 = 96;
    pub const BUTTON_B: i32 = 97;
    pub const BUTTON_C: i32 = 98;
    pub const BUTTON_X: i32 = 99;
    pub const BUTTON_Y: i32 = 100;
    pub const BUTTON_Z: i32 = 101;
    pub const BUTTON_L1: i32 = 102;
    pub const BUTTON_R1: i32 = 103;
    pub const BUTTON_L2: i32 = 104;
    pub const BUTTON_R2: i32 = 105;
    pub const BUTTON_THUMBL: i32 = 106;
    pub const BUTTON_THUMBR: i32 = 107;
    pub const BUTTON_START: i32 = 108;
    pub const BUTTON_SELECT: i32 = 109;
    pub const BUTTON_MODE: i32 = 110;
}

/// A stick or hat at its end. The range is even, so gilrs reads 0 as 0.
const STICK: AxisInfo = AxisInfo {
    min: -32766,
    max: 32766,
    deadzone: None,
};
const TRIGGER: AxisInfo = AxisInfo {
    min: 0,
    max: 32766,
    deadzone: None,
};

/// How far a hat is pushed before its D-pad button is down.
const HAT_DOWN: f32 = 0.5;

#[derive(Debug)]
pub struct Gilrs {
    gamepads: Vec<Gamepad>,
    events: VecDeque<Event>,
}

impl Gilrs {
    pub(crate) fn new() -> Result<Self, PlatformError> {
        Ok(Gilrs {
            gamepads: Vec::new(),
            events: VecDeque::new(),
        })
    }

    pub(crate) fn next_event(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Some(event);
            }
            self.take(input::pop()?);
        }
    }

    pub(crate) fn next_event_blocking(&mut self, timeout: Option<Duration>) -> Option<Event> {
        if let Some(event) = self.next_event() {
            return Some(event);
        }
        input::wait(timeout);
        self.next_event()
    }

    pub fn gamepad(&self, id: usize) -> Option<&Gamepad> {
        self.gamepads.get(id)
    }

    pub fn last_gamepad_hint(&self) -> usize {
        self.gamepads.len()
    }

    fn index(&self, device: i32) -> Option<usize> {
        self.gamepads
            .iter()
            .position(|pad| pad.connected && pad.device == device)
    }

    fn take(&mut self, input: Input) {
        match input {
            Input::Added {
                device,
                descriptor,
                name,
                vendor,
                product,
                trigger_axes,
            } => {
                if self.index(device).is_some() {
                    return;
                }
                let pad = Gamepad {
                    device,
                    descriptor,
                    name,
                    vendor,
                    product,
                    trigger_axes,
                    connected: true,
                    motion: Motion::default(),
                };
                // A pad that left and came back keeps its id.
                let old = self
                    .gamepads
                    .iter()
                    .position(|old| !old.connected && old.descriptor == pad.descriptor);
                let id = match old {
                    Some(id) => {
                        self.gamepads[id] = pad;
                        id
                    }
                    None => {
                        self.gamepads.push(pad);
                        self.gamepads.len() - 1
                    }
                };
                self.emit(id, EventType::Connected);
            }
            Input::Removed { device } => {
                if let Some(id) = self.index(device) {
                    self.gamepads[id].connected = false;
                    self.emit(id, EventType::Disconnected);
                }
            }
            Input::Key { device, code, down } => {
                let Some(id) = self.index(device) else {
                    return;
                };
                if let Some(button) = button(code, self.gamepads[id].trigger_axes) {
                    self.press(id, button, down);
                }
            }
            Input::Motion { device, motion } => {
                if let Some(id) = self.index(device) {
                    self.moved(id, motion);
                }
            }
        }
    }

    fn moved(&mut self, id: usize, now: Motion) {
        use native_ev_codes as nec;
        let before = std::mem::replace(&mut self.gamepads[id].motion, now);
        let mut axes = vec![
            (before.left_x, now.left_x, nec::AXIS_LSTICKX),
            (before.left_y, now.left_y, nec::AXIS_LSTICKY),
            (before.right_x, now.right_x, nec::AXIS_RSTICKX),
            (before.right_y, now.right_y, nec::AXIS_RSTICKY),
        ];
        if self.gamepads[id].trigger_axes {
            axes.push((before.left_trigger, now.left_trigger, nec::AXIS_LT2));
            axes.push((before.right_trigger, now.right_trigger, nec::AXIS_RT2));
        }
        for (before, now, axis) in axes {
            if before != now {
                let value = (now.clamp(-1.0, 1.0) * STICK.max as f32) as i32;
                self.emit(id, EventType::AxisValueChanged(value, crate::EvCode(axis)));
            }
        }
        // A D-pad that reports as a hat is its four buttons.
        for (before, now, button) in [
            (-before.hat_x, -now.hat_x, nec::BTN_DPAD_LEFT),
            (before.hat_x, now.hat_x, nec::BTN_DPAD_RIGHT),
            (-before.hat_y, -now.hat_y, nec::BTN_DPAD_UP),
            (before.hat_y, now.hat_y, nec::BTN_DPAD_DOWN),
        ] {
            if (before > HAT_DOWN) != (now > HAT_DOWN) {
                self.press(id, button, now > HAT_DOWN);
            }
        }
    }

    fn press(&mut self, id: usize, button: EvCode, down: bool) {
        self.emit(
            id,
            if down {
                EventType::ButtonPressed(crate::EvCode(button))
            } else {
                EventType::ButtonReleased(crate::EvCode(button))
            },
        );
    }

    fn emit(&mut self, id: usize, event: EventType) {
        self.events.push_back(Event::new(id, event));
    }
}

fn button(code: i32, trigger_axes: bool) -> Option<EvCode> {
    use native_ev_codes as nec;
    Some(match code {
        keycode::BUTTON_A | keycode::DPAD_CENTER => nec::BTN_SOUTH,
        keycode::BUTTON_B => nec::BTN_EAST,
        keycode::BUTTON_C => nec::BTN_C,
        keycode::BUTTON_X => nec::BTN_WEST,
        keycode::BUTTON_Y => nec::BTN_NORTH,
        keycode::BUTTON_Z => nec::BTN_Z,
        keycode::BUTTON_L1 => nec::BTN_LT,
        keycode::BUTTON_R1 => nec::BTN_RT,
        keycode::BUTTON_L2 if !trigger_axes => nec::BTN_LT2,
        keycode::BUTTON_R2 if !trigger_axes => nec::BTN_RT2,
        keycode::BUTTON_THUMBL => nec::BTN_LTHUMB,
        keycode::BUTTON_THUMBR => nec::BTN_RTHUMB,
        keycode::BUTTON_START => nec::BTN_START,
        keycode::BUTTON_SELECT => nec::BTN_SELECT,
        keycode::BUTTON_MODE => nec::BTN_MODE,
        keycode::DPAD_UP => nec::BTN_DPAD_UP,
        keycode::DPAD_DOWN => nec::BTN_DPAD_DOWN,
        keycode::DPAD_LEFT => nec::BTN_DPAD_LEFT,
        keycode::DPAD_RIGHT => nec::BTN_DPAD_RIGHT,
        _ => return None,
    })
}

#[derive(Debug)]
pub struct Gamepad {
    device: i32,
    descriptor: String,
    name: String,
    vendor: u16,
    product: u16,
    trigger_axes: bool,
    connected: bool,
    motion: Motion,
}

impl Gamepad {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Nil, so no SDL mapping matches: Android's codes are already the
    /// standard layout gilrs's default mapping names.
    pub fn uuid(&self) -> Uuid {
        Uuid::nil()
    }

    pub fn vendor_id(&self) -> Option<u16> {
        (self.vendor != 0).then_some(self.vendor)
    }

    pub fn product_id(&self) -> Option<u16> {
        (self.product != 0).then_some(self.product)
    }

    pub fn power_info(&self) -> PowerInfo {
        PowerInfo::Unknown
    }

    pub fn is_ff_supported(&self) -> bool {
        false
    }

    pub fn ff_device(&self) -> Option<FfDevice> {
        Some(FfDevice)
    }

    pub fn buttons(&self) -> &[EvCode] {
        &BUTTONS
    }

    pub fn axes(&self) -> &[EvCode] {
        &AXES
    }

    pub(crate) fn axis_info(&self, nec: EvCode) -> Option<&AxisInfo> {
        if nec == native_ev_codes::AXIS_LT2 || nec == native_ev_codes::AXIS_RT2 {
            Some(&TRIGGER)
        } else if AXES.contains(&nec) {
            Some(&STICK)
        } else {
            None
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }
}

const BUTTONS: [EvCode; 19] = {
    use native_ev_codes::*;
    [
        BTN_SOUTH,
        BTN_EAST,
        BTN_C,
        BTN_NORTH,
        BTN_WEST,
        BTN_Z,
        BTN_LT,
        BTN_RT,
        BTN_LT2,
        BTN_RT2,
        BTN_SELECT,
        BTN_START,
        BTN_MODE,
        BTN_LTHUMB,
        BTN_RTHUMB,
        BTN_DPAD_UP,
        BTN_DPAD_DOWN,
        BTN_DPAD_LEFT,
        BTN_DPAD_RIGHT,
    ]
};

const AXES: [EvCode; 6] = {
    use native_ev_codes::*;
    [
        AXIS_LSTICKX,
        AXIS_LSTICKY,
        AXIS_RSTICKX,
        AXIS_RSTICKY,
        AXIS_LT2,
        AXIS_RT2,
    ]
};

#[cfg(feature = "serde-serialize")]
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "serde-serialize", derive(Serialize, Deserialize))]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EvCode(u16);

impl EvCode {
    pub fn into_u32(self) -> u32 {
        self.0 as u32
    }
}

impl Display for EvCode {
    fn fmt(&self, f: &mut Formatter) -> FmtResult {
        self.0.fmt(f)
    }
}

pub mod native_ev_codes {
    use super::EvCode;

    pub const AXIS_LSTICKX: EvCode = EvCode(0);
    pub const AXIS_LSTICKY: EvCode = EvCode(1);
    pub const AXIS_LEFTZ: EvCode = EvCode(2);
    pub const AXIS_RSTICKX: EvCode = EvCode(3);
    pub const AXIS_RSTICKY: EvCode = EvCode(4);
    pub const AXIS_RIGHTZ: EvCode = EvCode(5);
    pub const AXIS_DPADX: EvCode = EvCode(6);
    pub const AXIS_DPADY: EvCode = EvCode(7);
    pub const AXIS_RT: EvCode = EvCode(8);
    pub const AXIS_LT: EvCode = EvCode(9);
    pub const AXIS_RT2: EvCode = EvCode(10);
    pub const AXIS_LT2: EvCode = EvCode(11);

    pub const BTN_SOUTH: EvCode = EvCode(12);
    pub const BTN_EAST: EvCode = EvCode(13);
    pub const BTN_C: EvCode = EvCode(14);
    pub const BTN_NORTH: EvCode = EvCode(15);
    pub const BTN_WEST: EvCode = EvCode(16);
    pub const BTN_Z: EvCode = EvCode(17);
    pub const BTN_LT: EvCode = EvCode(18);
    pub const BTN_RT: EvCode = EvCode(19);
    pub const BTN_LT2: EvCode = EvCode(20);
    pub const BTN_RT2: EvCode = EvCode(21);
    pub const BTN_SELECT: EvCode = EvCode(22);
    pub const BTN_START: EvCode = EvCode(23);
    pub const BTN_MODE: EvCode = EvCode(24);
    pub const BTN_LTHUMB: EvCode = EvCode(25);
    pub const BTN_RTHUMB: EvCode = EvCode(26);

    pub const BTN_DPAD_UP: EvCode = EvCode(27);
    pub const BTN_DPAD_DOWN: EvCode = EvCode(28);
    pub const BTN_DPAD_LEFT: EvCode = EvCode(29);
    pub const BTN_DPAD_RIGHT: EvCode = EvCode(30);
}
