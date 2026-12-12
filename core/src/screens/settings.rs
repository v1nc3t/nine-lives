use super::{BluetoothPopup, Files, WifiPopup};
use crate::app::App;
use crate::device::Phone;
use crate::settings::LEVEL_MAX;
use crate::sound::SOUNDS;
use crate::ui::{Action, Canvas, Event, Key, List, PAGE, ROW_H, TimePicker, View, WHITE, widgets};

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Back,
    Brightness,
    Wifi,
    Connect,
    Bluetooth,
    Pair,
    Time,
    TimeZone,
    Sleep,
    DeepSleep,
    PowerSaving,
    Led,
    LedColor,
    Theme,
    Sound,
    KeySound,
    Volume,
    SdCard,
}

/// In the order they are shown.
const ROWS: [Row; 18] = [
    Row::Back,
    Row::Brightness,
    Row::Wifi,
    Row::Connect,
    Row::Bluetooth,
    Row::Pair,
    Row::Time,
    Row::TimeZone,
    Row::Sleep,
    Row::DeepSleep,
    Row::PowerSaving,
    Row::Led,
    Row::LedColor,
    Row::Theme,
    Row::Sound,
    Row::KeySound,
    Row::Volume,
    Row::SdCard,
];

/// Up and down move between rows, left and right change the value, Enter switches it or opens what is behind it.
/// Backspace and ESC go back.
pub struct SettingsPage {
    list: List,
}

impl Default for SettingsPage {
    fn default() -> Self {
        Self { list: List::new(PAGE, ROW_H) }
    }
}

impl View<App> for SettingsPage {
    fn draw(&self, canvas: &mut Canvas, app: &App) {
        widgets::frame(canvas, PAGE);
        let s = &app.settings;
        self.list.draw(canvas, ROWS.len(), |canvas, index, area| {
            let mut value = |label: &str, text: &str, color| {
                widgets::label(canvas, area, label);
                widgets::value(canvas, area, text, color);
            };
            match ROWS[index] {
                Row::Wifi => value("wifi", on_off(app.wifi_enabled()), WHITE),
                Row::Bluetooth => value("bluetooth", on_off(app.bluetooth_enabled()), WHITE),
                Row::TimeZone => value("time zone", &s.timezone_label(), WHITE),
                Row::Sleep => value("sleep", s.sleep_label(), WHITE),
                Row::DeepSleep => value("deep sleep", s.deep_sleep_label(), WHITE),
                Row::PowerSaving => value("power saving", on_off(s.power_saving), WHITE),
                Row::LedColor => value("led color", s.led_color_label(), s.led_color()),
                Row::Theme => value("theme", s.theme().name, s.accent()),
                Row::Sound => value("sound", on_off(s.sound), WHITE),
                Row::KeySound => value("play sound", SOUNDS[s.key_sound as usize].name, WHITE),
                Row::Back => widgets::label(canvas, area, "<"),
                Row::Brightness => {
                    widgets::label(canvas, area, "brightness");
                    widgets::level(canvas, area, s.brightness, LEVEL_MAX);
                }
                Row::Led => {
                    widgets::label(canvas, area, "led");
                    widgets::level(canvas, area, s.led, LEVEL_MAX);
                }
                Row::Volume => {
                    widgets::label(canvas, area, "volume");
                    widgets::level(canvas, area, s.volume, LEVEL_MAX);
                }
                Row::Connect => {
                    widgets::label(canvas, area, "connect");
                    let ssid = app.status.ssid.as_deref().unwrap_or("not connected");
                    widgets::text_right(canvas, area, &widgets::fit(ssid, 14));
                }
                Row::Pair => {
                    widgets::label(canvas, area, "pair");
                    let phone = match app.status.phone {
                        Phone::Off | Phone::None => "not paired",
                        Phone::Away(_) => "paired",
                        Phone::Connected(_) => "connected",
                    };
                    widgets::text_right(canvas, area, phone);
                }
                Row::Time => {
                    widgets::label(canvas, area, "time");
                    widgets::text_right(canvas, area, &app.status.clock);
                }
                Row::SdCard => {
                    widgets::label(canvas, area, "sd card");
                    widgets::text_right(canvas, area, &sd_label(app.device.sd_size()));
                }
            }
        });
    }

    fn event(&mut self, event: Event, app: &mut App) -> Action<App> {
        let Event::Key(key) = event else { return Action::None };
        let row = ROWS[self.list.selected()];
        match key.nav() {
            Key::Enter => enter(row, app),
            Key::Left => Action::redraw_if(step(row, -1, app)),
            Key::Right => Action::redraw_if(step(row, 1, app)),
            key if key.is_back() => Action::Close,
            key => Action::redraw_if(self.list.key(key, ROWS.len())),
        }
    }
}

fn enter(row: Row, app: &mut App) -> Action<App> {
    match row {
        Row::Back => Action::Close,
        Row::Connect => Action::open(WifiPopup::new(app)),
        Row::Pair => Action::open(BluetoothPopup::new(app)),
        Row::SdCard => Action::open(Files::new(app)),
        Row::Time => {
            let now = app.clock_minutes();
            let set = |hours, minutes, app: &mut App| app.set_clock(hours, minutes);
            Action::open(TimePicker::new("set time", (now / 60) as u8, (now % 60) as u8, set))
        }
        Row::Wifi | Row::Bluetooth | Row::PowerSaving | Row::Sound => Action::redraw_if(step(row, 1, app)),
        _ => Action::None,
    }
}

/// Moves a row's value one step down (-1) or up (1). True if it changed.
fn step(row: Row, by: i8, app: &mut App) -> bool {
    match row {
        Row::Brightness => app.change(|s| s.step_brightness(by)),
        Row::Led => app.change(|s| s.step_led(by)),
        Row::Volume => app.change(|s| s.step_volume(by)),
        Row::TimeZone => app.change(|s| s.step_timezone(by)),
        Row::Sleep => app.change(|s| s.step_sleep(by)),
        Row::DeepSleep => app.change(|s| s.step_deep_sleep(by)),
        Row::LedColor => app.change(|s| s.cycle_led_color(by)),
        Row::Theme => app.change(|s| s.cycle_theme(by)),
        Row::KeySound => app.change(|s| s.cycle_key_sound(by)),
        // Either way flips a switch
        Row::Sound => app.change(|s| s.sound = !s.sound),
        Row::Wifi => {
            app.set_wifi(!app.wifi_enabled());
            true
        }
        Row::Bluetooth => {
            app.set_bluetooth(!app.bluetooth_enabled());
            true
        }
        Row::PowerSaving => {
            app.toggle_power_saving();
            true
        }
        Row::Back | Row::Connect | Row::Pair | Row::Time | Row::SdCard => false,
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn sd_label(size_mb: Option<u64>) -> String {
    match size_mb {
        None => "no card".into(),
        Some(mb) if mb >= 1024 => format!("{:.1}G", mb as f32 / 1024.0),
        Some(mb) => format!("{mb}M"),
    }
}
