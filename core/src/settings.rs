//! The user's settings. Each is a small number, so saving and loading them is the same for all of them.

use crate::sound::SOUNDS;
use crate::theme::{THEMES, Theme, theme_count};
use crate::ui::{Color, rgb};

pub const BRIGHTNESS_MIN: u8 = 1; // never fully off, so the screen can't be lost
pub const LEVEL_MAX: u8 = 10; // brightness, LED and volume
const TIMEZONE_UTC: u8 = 24; // the step for UTC: the steps are 30 minutes, from UTC-12:00
const TIMEZONE_MAX: u8 = 52; // UTC+14:00

/// Idle times to choose from, in seconds. 0 is never.
const TIMEOUTS: [(&str, u32); 8] =
    [("15s", 15), ("30s", 30), ("1m", 60), ("2m", 120), ("5m", 300), ("10m", 600), ("30m", 1800), ("never", 0)];
const TIMEOUT_MAX: u8 = TIMEOUTS.len() as u8 - 1;

const LED_COLORS: [(&str, u32); 9] = [
    ("red", 0xFF0000),
    ("orange", 0xFF6000),
    ("yellow", 0xFFD000),
    ("green", 0x00FF00),
    ("cyan", 0x00FFFF),
    ("blue", 0x0000FF),
    ("purple", 0x8000FF),
    ("pink", 0xFF40A0),
    ("white", 0xFFFFFF),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub brightness: u8,
    /// Idle time until the screen sleeps and until the chip powers down, as indexes into `TIMEOUTS`.
    pub sleep: u8,
    pub deep_sleep: u8,
    pub timezone: u8,
    pub theme: u8,
    pub led: u8,
    pub led_color: u8,
    pub sound: bool,
    /// The sound played on every key press, an index into `sound::SOUNDS`.
    pub key_sound: u8,
    pub volume: u8,
    pub wifi: bool,
    pub bluetooth: bool,
    /// Keeps Wi-Fi and Bluetooth off, whatever their own settings say, and the screen dark while asleep.
    pub power_saving: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            brightness: 7,
            sleep: 1,
            deep_sleep: 4,
            timezone: TIMEZONE_UTC,
            theme: 0,
            led: 0,
            led_color: 4,
            sound: true,
            key_sound: 0,
            volume: 5,
            wifi: false,
            bluetooth: false,
            power_saving: false,
        }
    }
}

impl Settings {
    /// Every setting with the name it is saved under, in flash and in the file on the SD card.
    pub fn entries(&self) -> [(&'static str, u8); 13] {
        [
            ("brightness", self.brightness),
            ("sleep", self.sleep),
            ("deepsleep", self.deep_sleep),
            ("timezone", self.timezone),
            ("theme", self.theme),
            ("led", self.led),
            ("ledcolor", self.led_color),
            ("sound", self.sound as u8),
            ("soundchoice", self.key_sound),
            ("volume", self.volume),
            ("wifi", self.wifi as u8),
            ("bluetooth", self.bluetooth as u8),
            ("saving", self.power_saving as u8),
        ]
    }

    /// Sets one saved setting, kept within its limits. Unknown names are ignored. Call [`fix`](Self::fix) after the last one.
    pub fn set(&mut self, name: &str, value: i64) {
        let up_to = |max: usize| value.clamp(0, max as i64) as u8;
        match name {
            "brightness" => self.brightness = up_to(LEVEL_MAX.into()).max(BRIGHTNESS_MIN),
            "sleep" => self.sleep = up_to(TIMEOUT_MAX.into()),
            "deepsleep" => self.deep_sleep = up_to(TIMEOUT_MAX.into()),
            "timezone" => self.timezone = up_to(TIMEZONE_MAX.into()),
            "theme" => self.theme = up_to(theme_count() - 1),
            "led" => self.led = up_to(LEVEL_MAX.into()),
            "ledcolor" => self.led_color = up_to(LED_COLORS.len() - 1),
            "sound" => self.sound = value != 0,
            "soundchoice" => self.key_sound = up_to(SOUNDS.len() - 1),
            "volume" => self.volume = up_to(LEVEL_MAX.into()),
            "wifi" => self.wifi = value != 0,
            "bluetooth" => self.bluetooth = value != 0,
            "saving" => self.power_saving = value != 0,
            _ => {}
        }
    }

    /// Deep sleep never comes before sleep.
    pub fn fix(&mut self) {
        self.deep_sleep = self.deep_sleep.max(self.sleep);
    }

    pub fn step_brightness(&mut self, by: i8) {
        self.brightness = step(self.brightness, by, LEVEL_MAX).max(BRIGHTNESS_MIN);
    }

    pub fn step_led(&mut self, by: i8) {
        self.led = step(self.led, by, LEVEL_MAX);
    }

    pub fn step_volume(&mut self, by: i8) {
        self.volume = step(self.volume, by, LEVEL_MAX);
    }

    pub fn step_timezone(&mut self, by: i8) {
        self.timezone = step(self.timezone, by, TIMEZONE_MAX);
    }

    /// Raising it past deep sleep pushes deep sleep up too.
    pub fn step_sleep(&mut self, by: i8) {
        self.sleep = step(self.sleep, by, TIMEOUT_MAX);
        self.fix();
    }

    /// Can't go below sleep.
    pub fn step_deep_sleep(&mut self, by: i8) {
        self.deep_sleep = step(self.deep_sleep, by, TIMEOUT_MAX);
        self.fix();
    }

    pub fn cycle_led_color(&mut self, by: i8) {
        self.led_color = cycle(self.led_color, by, LED_COLORS.len());
    }

    pub fn cycle_key_sound(&mut self, by: i8) {
        self.key_sound = cycle(self.key_sound, by, SOUNDS.len());
    }

    /// Also switches the LED to the theme's color.
    pub fn cycle_theme(&mut self, by: i8) {
        self.theme = cycle(self.theme, by, theme_count());
        if let Some(color) = LED_COLORS.iter().position(|(name, _)| *name == self.theme().led_color) {
            self.led_color = color as u8;
        }
    }

    pub fn theme(&self) -> &'static Theme {
        &THEMES[self.theme as usize]
    }

    pub fn accent(&self) -> Color {
        self.theme().accent()
    }

    pub fn sleep_label(&self) -> &'static str {
        TIMEOUTS[self.sleep as usize].0
    }

    pub fn deep_sleep_label(&self) -> &'static str {
        TIMEOUTS[self.deep_sleep as usize].0
    }

    /// Milliseconds without a key until the screen sleeps. None: never.
    pub fn sleep_ms(&self) -> Option<u32> {
        timeout_ms(self.sleep)
    }

    /// Milliseconds without a key until the chip powers down. None: never.
    pub fn deep_sleep_ms(&self) -> Option<u32> {
        timeout_ms(self.deep_sleep)
    }

    /// Offset from UTC, negative west of it.
    pub fn timezone_minutes(&self) -> i32 {
        (self.timezone as i32 - TIMEZONE_UTC as i32) * 30
    }

    /// E.g. "UTC", "UTC+2" or "UTC-3:30".
    pub fn timezone_label(&self) -> String {
        let minutes = self.timezone_minutes();
        let sign = if minutes < 0 { '-' } else { '+' };
        match (minutes.abs() / 60, minutes.abs() % 60) {
            (0, 0) => "UTC".to_string(),
            (hours, 0) => format!("UTC{sign}{hours}"),
            (hours, rest) => format!("UTC{sign}{hours}:{rest:02}"),
        }
    }

    pub fn led_color_label(&self) -> &'static str {
        LED_COLORS[self.led_color as usize].0
    }

    pub fn led_color(&self) -> Color {
        rgb(LED_COLORS[self.led_color as usize].1)
    }

    /// Red, green and blue for the LED. Squared, so the low steps are really dim: the LED is blinding at full.
    pub fn led_rgb(&self) -> [u8; 3] {
        let color = LED_COLORS[self.led_color as usize].1;
        [16, 8, 0].map(|shift| ((color >> shift & 0xFF) * squared(self.led) as u32 / 255) as u8)
    }

    /// Screen brightness out of 255, squared like the LED.
    pub fn brightness_pwm(&self) -> u8 {
        squared(self.brightness)
    }

    /// Speaker volume out of 255, squared too.
    pub fn volume_pwm(&self) -> u8 {
        squared(self.volume)
    }
}

fn step(value: u8, by: i8, max: u8) -> u8 {
    value.saturating_add_signed(by).min(max)
}

/// Like `step`, but goes round: after the last one comes the first.
fn cycle(value: u8, by: i8, count: usize) -> u8 {
    (value as i32 + by as i32).rem_euclid(count as i32) as u8
}

fn squared(level: u8) -> u8 {
    (level as u32 * level as u32 * 255 / (LEVEL_MAX as u32 * LEVEL_MAX as u32)) as u8
}

fn timeout_ms(index: u8) -> Option<u32> {
    match TIMEOUTS[index as usize].1 {
        0 => None,
        seconds => Some(seconds * 1000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_can_be_set_back() {
        let mut changed = Settings::default();
        for (name, value) in Settings::default().entries() {
            changed.set(name, if value == 0 { 1 } else { value as i64 - 1 });
        }
        changed.fix();
        for ((name, a), (_, b)) in Settings::default().entries().into_iter().zip(changed.entries()) {
            assert_ne!(a, b, "{name} was not set");
        }
        let mut copy = Settings::default();
        for (name, value) in changed.entries() {
            copy.set(name, value.into());
        }
        assert_eq!(copy, changed);
    }

    #[test]
    fn wild_values_are_kept_in_range() {
        for value in [i64::MIN, -1, 99, i64::MAX] {
            let mut s = Settings::default();
            for (name, _) in Settings::default().entries() {
                s.set(name, value);
            }
            s.fix();
            // Each of these would panic on an index out of range
            let _ = (s.theme(), s.sleep_label(), s.deep_sleep_label(), s.led_color(), s.timezone_label());
            assert!((BRIGHTNESS_MIN..=LEVEL_MAX).contains(&s.brightness));
        }
    }

    #[test]
    fn deep_sleep_is_never_before_sleep() {
        let mut s = Settings { sleep: 4, deep_sleep: 4, ..Settings::default() };
        s.step_sleep(1);
        assert_eq!((s.sleep, s.deep_sleep), (5, 5));
        s.step_deep_sleep(-1);
        assert_eq!(s.deep_sleep, 5);
    }

    #[test]
    fn timezone_labels() {
        let label = |timezone| Settings { timezone, ..Settings::default() }.timezone_label();
        assert_eq!(
            [0, 23, 24, 25, 28, 35, 52].map(label),
            ["UTC-12", "UTC-0:30", "UTC", "UTC+0:30", "UTC+2", "UTC+5:30", "UTC+14"]
        );
    }

    #[test]
    fn every_theme_has_an_led_color() {
        for theme in THEMES {
            assert!(LED_COLORS.iter().any(|(name, _)| *name == theme.led_color), "{}", theme.name);
        }
        let mut s = Settings::default();
        s.cycle_theme(-1);
        assert_eq!((s.theme().name, s.led_color_label()), ("white", "white"));
    }
}
