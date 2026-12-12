//! The keyboard and BtnGO. A timer interrupt looks at them, which takes microseconds, and wakes the main task only when
//! something changed.
//!
//! Interrupts from the keys themselves are not possible on the Cardputer: its 8 rows are behind a decoder chip that switches
//! on one at a time, so a key only shows while its row is being looked at. The Cardputer-Adv has a keyboard chip that does
//! this work, and only its "I have news" pin is checked.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cardputer_idf::cardputer_core::keyboard::{KeyList, Point2D, io_matrix};
use cardputer_idf::{Board, M5Cardputer};
use esp_idf_svc::sys::{self, EspError};
use esp_idf_svc::timer::{EspTaskTimerService, EspTimer};

use crate::waker::wake;

pub const BUTTON_PIN: i32 = 0; // BtnGO, low when pressed
const ADV_NEWS_PIN: i32 = 11; // the keyboard chip's interrupt, low while it has key events

const AWAKE: Duration = Duration::from_millis(20); // also longer than the contacts bounce
const ASLEEP: Duration = Duration::from_millis(80); // about as short as a tap gets

/// What was held down after a change.
#[derive(Clone, Default, PartialEq)]
pub struct Held {
    pub keys: Vec<Point2D>,
    pub button: bool,
}

pub struct Input {
    timer: EspTimer<'static>,
    changes: Arc<Mutex<Vec<Held>>>,
    adv: bool,
}

impl Input {
    /// `m5` must have been started with its keyboard: that sets up the pins.
    pub fn new(m5: &M5Cardputer) -> Result<Self, EspError> {
        let adv = m5.get_board() == Board::M5CardputerADV;
        let changes = Arc::new(Mutex::new(Vec::new()));
        let queue = changes.clone();
        // BtnGO may still be down from waking the chip: that is not a new press
        let mut last = Held { keys: Vec::new(), button: is_low(BUTTON_PIN) };
        let timer = EspTaskTimerService::new()?.timer(move || {
            let now = Held { keys: if adv { Vec::new() } else { scan() }, button: is_low(BUTTON_PIN) };
            if now != last || (adv && is_low(ADV_NEWS_PIN)) {
                last = now.clone();
                queue.lock().unwrap().push(now);
                wake();
            }
        })?;
        timer.every(AWAKE)?;
        Ok(Self { timer, changes, adv })
    }

    /// Looks less often while the device sleeps.
    pub fn set_asleep(&self, asleep: bool) {
        if let Err(error) = self.timer.every(if asleep { ASLEEP } else { AWAKE }) {
            log::error!("keyboard timer: {error}");
        }
    }

    pub fn stop(&self) {
        let _ = self.timer.cancel();
    }

    /// The changes since the last call, oldest first. None is lost while the main task is busy.
    pub fn take(&self, m5: &mut M5Cardputer) -> Vec<Held> {
        let changes = std::mem::take(&mut *self.changes.lock().unwrap());
        if !self.adv {
            return changes;
        }
        let Some(button) = changes.last().map(|held| held.button) else { return changes };
        // The chip hands out one key event at a time
        const MAX_EVENTS: usize = 10;
        let mut events = Vec::new();
        while events.is_empty() || (is_low(ADV_NEWS_PIN) && events.len() < MAX_EVENTS) {
            m5.keyboard.update_key_list();
            events.push(Held { keys: m5.keyboard.key_list().to_vec(), button });
        }
        events
    }
}

/// Switches on the rows one by one and reads the 7 columns of each. A pressed key connects its column to its row.
fn scan() -> Vec<Point2D> {
    const SETTLE_US: u32 = 3; // until the columns have risen again after the row before
    let mut keys = KeyList::new();
    for row in 0..8u8 {
        for (bit, pin) in io_matrix::OUTPUT_LIST.into_iter().enumerate() {
            // SAFETY: the keyboard's pins; only this timer drives them
            unsafe { sys::gpio_set_level(pin, (row >> bit & 1).into()) };
        }
        // SAFETY: only waits
        unsafe { sys::esp_rom_delay_us(SETTLE_US) };
        let columns = io_matrix::INPUT_LIST.into_iter().enumerate().fold(0, |bits, (i, pin)| bits | (is_low(pin) as u8) << i);
        io_matrix::decode(row, columns, &mut keys);
    }
    keys.to_vec()
}

pub fn is_low(pin: i32) -> bool {
    // SAFETY: only reads a pin
    unsafe { sys::gpio_get_level(pin) == 0 }
}
