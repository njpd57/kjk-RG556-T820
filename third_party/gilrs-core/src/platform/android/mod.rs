//! Gamepads on Android. Android gives controller input to the activity, not
//! to native code, so this backend reads no device itself. The app's Java
//! side sends each device and event here (`crate::android`), and `Gilrs`
//! hands them on as gilrs events.

mod ff;
mod gamepad;
pub mod input;

pub use self::ff::Device as FfDevice;
pub use self::gamepad::{native_ev_codes, EvCode, Gamepad, Gilrs};

/// Android's sticks read positive when pushed down.
pub const IS_Y_AXIS_REVERSED: bool = true;
