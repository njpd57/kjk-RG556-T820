use std::time::Duration;

/// Rumble is not sent to Android devices yet.
#[derive(Debug)]
pub struct Device;

impl Device {
    pub fn set_ff_state(&mut self, _strong: u16, _weak: u16, _min_duration: Duration) {}
}
