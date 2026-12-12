use crate::app::App;
use crate::device::Phone;
use crate::ui::{Action, Canvas, Event, GREEN, Key, LIGHT_GREY, RED, View, WHITE, modal};

/// The name the phone shows.
pub const NAME: &str = "cardputer";

/// The phone link. Opening it switches Bluetooth on and lets a phone pair; the phone reconnects by itself later.
/// Enter or BtnGO forgets the remembered phone, Tab turns Bluetooth off, Backspace or ESC closes.
pub struct BluetoothPopup;

impl BluetoothPopup {
    pub fn new(app: &mut App) -> Self {
        if !app.settings.power_saving {
            app.device.bluetooth_pairing(true); // first, so it starts out looking for a new phone
            app.set_bluetooth(true);
        }
        Self
    }
}

impl View<App> for BluetoothPopup {
    fn draw(&self, canvas: &mut Canvas, app: &App) {
        const OFF: &str = "tab: off   esc: close";
        const FORGET: &str = "enter: forget  tab: off  esc: close";
        let pair = format!("pair with '{NAME}'");
        let (message, color, detail, hint) = match &app.status.phone {
            _ if app.settings.power_saving => ("power saving is on", WHITE, "", "esc: close"),
            Phone::Off => ("couldn't start", RED, "switch it off and on again", OFF),
            Phone::None => ("waiting for phone", WHITE, pair.as_str(), OFF),
            Phone::Away(address) => ("not connected", WHITE, address.as_str(), FORGET),
            Phone::Connected(address) => ("connected", GREEN, address.as_str(), FORGET),
        };
        modal::frame(canvas, "bluetooth");
        modal::message(canvas, 50, message, color);
        modal::detail(canvas, 68, detail, LIGHT_GREY);
        modal::hint(canvas, hint);
    }

    fn event(&mut self, event: Event, app: &mut App) -> Action<App> {
        let key = match event {
            Event::Key(key) => key,
            Event::Button => Key::Enter,
        };
        match key {
            Key::Enter if app.settings.power_saving => Action::Close,
            Key::Enter => {
                if matches!(app.status.phone, Phone::Away(_) | Phone::Connected(_)) {
                    app.device.bluetooth_forget();
                }
                Action::Redraw
            }
            Key::Tab if !app.settings.power_saving => {
                app.set_bluetooth(false);
                Action::Close
            }
            key if key.is_back() => Action::Close,
            _ => Action::None,
        }
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn closed(&mut self, app: &mut App) {
        app.device.bluetooth_pairing(false);
    }
}
