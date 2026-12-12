//! nine lives: firmware for the M5Stack Cardputer.
//!
//! Only the code that needs the hardware is here. The screens, the UI framework and the logic are in `core/`, which also
//! runs on a PC. Run this with `cargo run` (flashes the device and opens the serial monitor).

mod bluetooth;
mod board;
mod flash;
mod input;
mod led;
mod power;
mod sd;
mod waker;
mod wifi;

use cardputer_idf::{Board as Model, M5Cardputer, millis};
use esp_idf_svc::hal::peripherals::Peripherals;
use nine_lives_core::app::App;
use nine_lives_core::boot::BootAnimation;
use nine_lives_core::settings::Settings;
use nine_lives_core::shell::Shell;
use nine_lives_core::sound::Player;
use nine_lives_core::ui::{Canvas, Event, KeyTracker};

use crate::board::Board;
use crate::input::Input;
use crate::led::Led;
use crate::power::Idle;
use crate::waker::Waker;

const BOOT_MS: u32 = 5000;
const BATTERY_MS: u32 = 55_000; // how often to measure it: each time the clock changes, so it costs no extra waking up
// A running speaker keeps its amplifier on and the chip awake, so it is switched off after this long without a sound
const SPEAKER_IDLE_MS: u32 = 1000;

pub struct Firmware {
    m5: M5Cardputer,
    led: Led,
    input: Input,
    waker: Waker,
    shell: Shell,
    canvas: Canvas,
    keys: KeyTracker,
    player: Player,
    played: u32,   // when the last note started
    measured: u32, // when the battery was
    idle: Idle,
    applied: Option<Settings>, // the settings the screen, LED and speaker have now
}

fn main() {
    // Must be called once, or some ESP-IDF runtime patches may not be linked in
    esp_idf_svc::sys::link_patches();
    // Sends the `log` crate's output (log::info! and friends) to the ESP-IDF logger
    esp_idf_svc::log::EspLogger::initialize_default();
    power::release_pins();

    // Without the hardware there is nothing to show an error on: these stop with a message on the serial monitor
    let waker = Waker::new();
    let peripherals = Peripherals::take().expect("peripherals taken twice");
    let m5 = M5Cardputer::begin(peripherals, true).expect("the Cardputer did not start");
    let input = Input::new(&m5).expect("the keyboard did not start");
    // SAFETY: M5Cardputer leaves the LED, the SD card and the radios unused (`m5.rest`), and each is taken once, here
    let (led, board) = unsafe { (Led::new().expect("the LED did not start"), Board::new().expect("the flash did not start")) };

    let (settings, networks) = (board.saved_settings(), board.saved_networks());
    let mut firmware = Firmware {
        m5,
        led,
        input,
        waker,
        shell: Shell::new(App::new(Box::new(board), settings, networks)),
        canvas: Canvas::new(),
        keys: KeyTracker::default(),
        player: Player::default(),
        played: 0,
        measured: 0,
        idle: Idle::default(),
        applied: None,
    };
    firmware.run()
}

impl Firmware {
    fn run(&mut self) -> ! {
        self.measure_battery();
        if !power::woke_up() {
            self.apply_settings();
            self.boot_animation();
        }
        // The Adv's keyboard driver waits for a change on a pin, which light sleep would miss
        let light_sleep = self.m5.get_board() == Model::M5Cardputer;
        if let Err(error) = power::save_power(light_sleep) {
            log::error!("can't save power: {error}");
        }
        self.draw();
        self.applied = None; // save_power() switched the backlight off
        self.shell.app.apply_radios();
        self.idle.used(false);

        // Every round handles all there is to do, then sleeps until an interrupt or the next deadline
        loop {
            self.handle_input();
            if millis().wrapping_sub(self.measured) >= BATTERY_MS {
                self.measure_battery();
            }
            self.shell.tick();
            self.apply_settings();
            let sound = self.play_sound();
            let sleep = self.sleep_if_idle();
            if self.draw() {
                continue; // a screen may have more to do once it is shown
            }
            self.waker.wait(self.shell.next_tick().min(sound).min(sleep));
        }
    }

    fn handle_input(&mut self) {
        for held in self.input.take(&mut self.m5) {
            let button = held.button && !self.idle.button_held();
            self.idle.used(held.button);
            let keys = self.keys.update(&held.keys);
            self.shell.app.caps = self.keys.caps();
            for event in keys.into_iter().map(Event::Key).chain(button.then_some(Event::Button)) {
                self.shell.event(event);
                // After the event: switching sound on is heard, and a newly picked sound plays at once
                let settings = &self.shell.app.settings;
                if settings.sound {
                    self.player.play(settings.key_sound, millis());
                }
            }
        }
    }

    fn measure_battery(&mut self) {
        self.measured = millis();
        self.shell.app.battery = self.m5.power.get_battery_level().clamp(0, 100) as u8;
    }

    /// Passes changed settings on to the screen, the LED and the speaker.
    fn apply_settings(&mut self) {
        let settings = self.shell.app.settings;
        if self.applied == Some(settings) {
            return;
        }
        self.applied = Some(settings);
        self.m5.display.set_brightness(settings.brightness_pwm());
        self.m5.speaker.set_volume(settings.volume_pwm());
        self.led.set(settings.led_rgb());
        if !settings.sound {
            self.speaker_off();
        }
    }

    /// Shows what changed. Returns whether anything did.
    fn draw(&mut self) -> bool {
        let drawn = self.shell.draw(&mut self.canvas);
        if drawn {
            self.flush();
        }
        drawn
    }

    /// Shows the canvas on the screen.
    fn flush(&mut self) {
        if self.canvas.flush(&mut self.m5.display).is_err() {
            log::warn!("the screen did not answer");
        }
    }

    /// Plays the next note if it is time. Returns in how many ms to call it again.
    fn play_sound(&mut self) -> u32 {
        let now = millis();
        if let Some(note) = self.player.update(now) {
            self.m5.speaker.tone(note.hz.into(), note.ms.into());
            self.played = now;
        }
        if let Some(next) = self.player.next_update(now) {
            return next;
        }
        if !self.m5.speaker.is_running() {
            return u32::MAX;
        }
        let left = SPEAKER_IDLE_MS.saturating_sub(now.wrapping_sub(self.played));
        if left == 0 {
            self.speaker_off();
            return u32::MAX;
        }
        left
    }

    fn speaker_off(&mut self) {
        self.player.stop();
        if self.m5.speaker.is_running() {
            self.m5.speaker.end();
        }
    }

    /// Plays the boot animation and holds its last frame, `BOOT_MS` in all. Any key ends it.
    fn boot_animation(&mut self) {
        let start = millis();
        let mut animation = BootAnimation::new().inspect_err(|error| log::warn!("boot animation: {error}")).ok();
        let mut next = 0; // when the next frame is due, from the start; decoding counts towards a frame's time
        loop {
            let now = millis() - start;
            if now >= BOOT_MS || self.input.take(&mut self.m5).iter().any(|held| held.button || !held.keys.is_empty()) {
                break;
            }
            if now < next {
                self.waker.wait(next.min(BOOT_MS) - now);
                continue;
            }
            match animation.as_mut().and_then(|animation| animation.next_frame(&mut self.canvas)) {
                Some(delay) => {
                    next += delay.as_millis() as u32;
                    self.flush();
                }
                None => next = BOOT_MS,
            }
        }
        self.canvas.clear();
    }
}
