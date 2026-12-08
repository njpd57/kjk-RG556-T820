//! What the Java side sends: devices coming and going, key codes and axis
//! values, exactly as Android names them. The queue is global because the
//! activity's input callbacks exist before `Gilrs` does.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The axes of one `MotionEvent`, in Android's ranges: sticks and hat
/// `-1..=1`, triggers `0..=1`. The Java side fills the right stick from
/// `AXIS_Z`/`AXIS_RZ` and the triggers from `AXIS_LTRIGGER`/`AXIS_RTRIGGER`,
/// or `AXIS_BRAKE`/`AXIS_GAS` on pads that use those.
#[derive(Debug, Clone, Copy, Default)]
pub struct Motion {
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub hat_x: f32,
    pub hat_y: f32,
}

#[derive(Debug, Clone)]
pub enum Input {
    Added {
        device: i32,
        /// `InputDevice.getDescriptor`, stable across reconnects.
        descriptor: String,
        name: String,
        vendor: u16,
        product: u16,
        /// Whether the triggers report as axes. Such a pad also sends
        /// `KEYCODE_BUTTON_L2`/`R2`, which are then ignored.
        trigger_axes: bool,
    },
    Removed {
        device: i32,
    },
    Key {
        device: i32,
        code: i32,
        down: bool,
    },
    Motion {
        device: i32,
        motion: Motion,
    },
}

static QUEUE: Mutex<VecDeque<Input>> = Mutex::new(VecDeque::new());
static ARRIVED: Condvar = Condvar::new();

/// A cap for a queue nothing reads (before the app starts, or while it is
/// suspended). Device changes are never dropped.
const MOST: usize = 4096;

/// Adds one input, from any thread.
pub fn push(input: Input) {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    if queue.len() >= MOST && matches!(input, Input::Motion { .. }) {
        return;
    }
    queue.push_back(input);
    ARRIVED.notify_all();
}

pub(super) fn pop() -> Option<Input> {
    QUEUE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pop_front()
}

pub(super) fn wait(timeout: Option<Duration>) {
    let queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    let timeout = timeout.unwrap_or(Duration::from_secs(1));
    let _ = ARRIVED.wait_timeout_while(queue, timeout, |queue| queue.is_empty());
}
