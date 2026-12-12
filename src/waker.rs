//! Lets the main task sleep until something happens. Timers and the radios call [`wake`] from their own tasks.

use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};

use esp_idf_svc::hal::delay::TickType;
use esp_idf_svc::hal::task::notification::{Notification, Notifier};

static MAIN: OnceLock<Arc<Notifier>> = OnceLock::new();

/// Wakes the main task. If it is busy, its next [`Waker::wait`] returns at once, so nothing gets lost.
pub fn wake() {
    if let Some(main) = MAIN.get() {
        // SAFETY: the main task never ends
        unsafe { main.notify_and_yield(NonZeroU32::MIN) };
    }
}

/// The main task's side.
pub struct Waker(Notification);

impl Waker {
    /// Call from the main task.
    pub fn new() -> Self {
        let notification = Notification::new();
        let _ = MAIN.set(notification.notifier());
        Self(notification)
    }

    /// Sleeps until [`wake`] is called, but at most this long. The chip goes into light sleep meanwhile if it can.
    pub fn wait(&self, ms: u32) {
        self.0.wait(TickType::new_millis(ms.into()).ticks());
    }
}
