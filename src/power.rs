//! Saving power.
//!
//! The main task only runs when something happens (see waker.rs). Whenever nothing runs, ESP-IDF puts the chip into light
//! sleep by itself: RAM, pins and the backlight stay as they are, and it is back within a millisecond. On top of that,
//! after a while without a key, come the sleep screen and then deep sleep, where the chip is off.

use std::thread::sleep;
use std::time::Duration;

use cardputer_idf::cardputer_core::keyboard::io_matrix;
use cardputer_idf::millis;
use esp_idf_svc::sys;
use nine_lives_core::settings::Settings;
use nine_lives_core::ui::{Align, Font, HEIGHT, WHITE, WIDTH};

use crate::Firmware;
use crate::input::{BUTTON_PIN, is_low};

const BACKLIGHT_PIN: i32 = 38;
const SCREEN_RESET_PIN: i32 = 33;
const IR_PIN: i32 = 44; // the infrared LED; unused, so kept off

/// Every pin the firmware drives, with its idle level for deep sleep. The chip lets go of its pins when it powers down,
/// and a floating one can leave the backlight, speaker, keyboard or screen drawing milliamps.
const PARKED_PINS: [(i32, u32); 17] = [
    (BACKLIGHT_PIN, 0),
    (21, 0), // LED
    (8, 0),  // keyboard
    (9, 0),
    (11, 0),
    (41, 0), // speaker
    (42, 0),
    (43, 0),               // ... also the microphone's clock
    (SCREEN_RESET_PIN, 1), // screen (high: not in reset)
    (34, 0),
    (35, 0),
    (36, 0),
    (37, 1), // ... select (high: not selected)
    (12, 1), // SD card select (high: not selected)
    (40, 0),
    (14, 0),
    (IR_PIN, 0),
];

const BUSY_MHZ: i32 = 80; // plenty for the screens
const IDLE_MHZ: i32 = 40;

const SLEEP_BRIGHTNESS: u8 = 5; // of 255: readable in the dark
const HOLD_MS: u32 = 5000; // holding BtnGO this long powers down

// SAFETY, for all the `unsafe` blocks here: plain calls into ESP-IDF with valid pin numbers and settings

/// Takes back the pins that were held through deep sleep. Call before anything else drives a pin.
pub fn release_pins() {
    unsafe {
        sys::gpio_deep_sleep_hold_dis();
        for (pin, _) in PARKED_PINS {
            sys::gpio_hold_dis(pin);
        }
    }
    drive(IR_PIN, 0);
}

/// True if BtnGO woke the chip from deep sleep, false after a reset. Only means something before the first light sleep.
pub fn woke_up() -> bool {
    unsafe { sys::esp_sleep_get_wakeup_cause() == sys::esp_sleep_source_t_ESP_SLEEP_WAKEUP_EXT0 }
}

/// From now on the chip slows down, and goes into light sleep if `light_sleep`, whenever it has nothing to do.
/// Call after the display has started. `brightness` is the backlight's level; this sets it up again.
pub fn save_power(light_sleep: bool) -> Result<(), sys::EspError> {
    // Light sleep disconnects all pins unless told not to
    let inputs = io_matrix::INPUT_LIST.into_iter().chain([BUTTON_PIN]);
    for pin in PARKED_PINS.into_iter().map(|(pin, _)| pin).chain(inputs) {
        sys::esp!(unsafe { sys::gpio_sleep_sel_dis(pin) })?;
    }
    keep_backlight_on()?;
    let config = sys::esp_pm_config_t { max_freq_mhz: BUSY_MHZ, min_freq_mhz: IDLE_MHZ, light_sleep_enable: light_sleep };
    sys::esp!(unsafe { sys::esp_pm_configure((&raw const config).cast()) })
}

/// The backlight is dimmed by switching it on and off fast, by a timer that stops in light sleep. This sets the same timer
/// up again (the display driver's: timer 0, channel 0), on a clock that keeps running.
fn keep_backlight_on() -> Result<(), sys::EspError> {
    let timer = sys::ledc_timer_config_t {
        speed_mode: sys::ledc_mode_t_LEDC_LOW_SPEED_MODE,
        duty_resolution: sys::ledc_timer_bit_t_LEDC_TIMER_8_BIT,
        timer_num: sys::ledc_timer_t_LEDC_TIMER_0,
        freq_hz: 256,
        clk_cfg: sys::soc_periph_ledc_clk_src_legacy_t_LEDC_USE_RC_FAST_CLK,
        ..Default::default()
    };
    let channel = sys::ledc_channel_config_t {
        gpio_num: BACKLIGHT_PIN,
        speed_mode: sys::ledc_mode_t_LEDC_LOW_SPEED_MODE,
        channel: sys::ledc_channel_t_LEDC_CHANNEL_0,
        timer_sel: sys::ledc_timer_t_LEDC_TIMER_0,
        duty: 0, // the caller sets the brightness again
        sleep_mode: sys::ledc_sleep_mode_t_LEDC_SLEEP_MODE_KEEP_ALIVE,
        ..Default::default()
    };
    sys::esp!(unsafe { sys::ledc_timer_config(&timer) })?;
    sys::esp!(unsafe { sys::ledc_channel_config(&channel) })
}

fn drive(pin: i32, level: u32) {
    unsafe {
        sys::esp_rom_gpio_pad_select_gpio(pin as u32); // take it back from the LED's or speaker's driver
        sys::gpio_set_level(pin, level);
        sys::gpio_set_direction(pin, sys::gpio_mode_t_GPIO_MODE_OUTPUT);
    }
}

/// When the device was last used.
#[derive(Default)]
pub struct Idle {
    since: u32,
    button_since: Option<u32>, // BtnGO is being held
}

impl Idle {
    /// A key or BtnGO went down or up.
    pub fn used(&mut self, button: bool) {
        self.since = millis();
        self.button_since = button.then(|| self.button_since.unwrap_or(self.since));
    }

    pub fn button_held(&self) -> bool {
        self.button_since.is_some()
    }

    fn until_deep_sleep(&self, settings: &Settings) -> u32 {
        let idle = settings.deep_sleep_ms().map(|limit| left(self.since, limit));
        let held = self.button_since.map(|since| left(since, HOLD_MS));
        idle.into_iter().chain(held).min().unwrap_or(u32::MAX)
    }

    fn until_sleep(&self, settings: &Settings) -> u32 {
        settings.sleep_ms().map_or(u32::MAX, |limit| left(self.since, limit))
    }
}

/// Ms left of `limit`.
fn left(since: u32, limit: u32) -> u32 {
    limit.saturating_sub(millis().wrapping_sub(since))
}

impl Firmware {
    /// Sleeps if it is time to, and returns when a key wakes the device. Returns in how many ms to call it again.
    pub fn sleep_if_idle(&mut self) -> u32 {
        let settings = self.shell.app.settings;
        if self.idle.until_deep_sleep(&settings) == 0 {
            self.deep_sleep();
        }
        if self.idle.until_sleep(&settings) == 0 {
            self.sleep_screen();
            return 0;
        }
        self.idle.until_deep_sleep(&settings).min(self.idle.until_sleep(&settings))
    }

    /// A big, dim clock until a key is pressed, or just a dark screen with power saving on.
    fn sleep_screen(&mut self) {
        let settings = self.shell.app.settings;
        let dark = settings.power_saving;
        let clock = |firmware: &Self| if dark { String::new() } else { firmware.shell.app.clock_text() };

        self.speaker_off();
        self.led.set([0; 3]);
        self.input.set_asleep(true);
        self.wifi_low_power(true);
        self.m5.display.set_brightness(0);
        let mut shown = clock(self);
        self.show_clock(&shown);
        if !dark {
            self.m5.display.set_brightness(SLEEP_BRIGHTNESS);
        }

        while !self.woken_by_key() {
            if self.idle.until_deep_sleep(&settings) == 0 {
                self.deep_sleep();
            }
            self.shell.tick(); // keeps the radios connected
            let now = clock(self);
            if now != shown {
                self.show_clock(&now);
                shown = now;
            }
            self.waker.wait(self.shell.next_tick().min(self.idle.until_deep_sleep(&settings)));
        }

        self.m5.display.set_brightness(0);
        self.input.set_asleep(false);
        self.wifi_low_power(false);
        self.shell.invalidate();
        self.draw();
        self.applied = None; // brightness and LED come back
    }

    /// True if a key or BtnGO went down. It does nothing else than waking the device.
    fn woken_by_key(&mut self) -> bool {
        let mut woken = false;
        for held in self.input.take(&mut self.m5) {
            let pressed = !self.keys.update(&held.keys).is_empty() || !held.keys.is_empty();
            if pressed || held.button {
                woken = true;
                self.idle.used(held.button);
            } else {
                self.idle.button_since = None; // it was held down while the screen went to sleep
            }
        }
        woken
    }

    fn show_clock(&mut self, text: &str) {
        self.canvas.clear();
        self.canvas.text(text, WIDTH / 2, HEIGHT / 2, Font::Huge, Align::Center, WHITE);
        self.flush();
    }

    /// A connected radio wakes up for fewer of the router's messages.
    fn wifi_low_power(&self, on: bool) {
        if self.shell.app.wifi_enabled() {
            let mode = if on { sys::wifi_ps_type_t_WIFI_PS_MAX_MODEM } else { sys::wifi_ps_type_t_WIFI_PS_MIN_MODEM };
            unsafe { sys::esp_wifi_set_ps(mode) };
        }
    }

    /// Powers the chip down. BtnGO starts it again, from the beginning; only the clock runs on.
    fn deep_sleep(&mut self) -> ! {
        self.input.stop();
        self.m5.display.set_brightness(0);
        self.led.set([0; 3]);
        self.speaker_off();
        self.m5.mic.end();
        self.shell.app.device.wifi_power(false);
        self.shell.app.device.bluetooth_power(false, 0);
        self.shell.app.device.sd_unmount();

        // A reset leaves the screen's controller asleep
        drive(SCREEN_RESET_PIN, 0);
        sleep(Duration::from_millis(1));
        for (pin, level) in PARKED_PINS {
            drive(pin, level);
            unsafe { sys::gpio_hold_en(pin) };
        }

        // Holding BtnGO may have brought us here, and it would wake the chip at once. So would its contacts bouncing.
        while is_low(BUTTON_PIN) {
            sleep(Duration::from_millis(20));
        }
        sleep(Duration::from_millis(50));

        unsafe {
            sys::gpio_deep_sleep_hold_en();
            sys::esp_sleep_disable_wakeup_source(sys::esp_sleep_source_t_ESP_SLEEP_WAKEUP_ALL); // light sleep's timer
            sys::esp_sleep_enable_ext0_wakeup(BUTTON_PIN, 0);
            sys::esp_deep_sleep_start()
        }
    }
}
