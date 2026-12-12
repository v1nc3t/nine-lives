//! The strip at the top: the clock on the left; Bluetooth, Wi-Fi and the battery on the right.

use crate::app::App;
use crate::device::Phone;
use crate::ui::{Align, Area, BLACK, Canvas, Color, Font, GREY, RED, STATUS_BAR_H, WHITE, WIDTH};

const LOW_BATTERY: u8 = 15; // percent

pub fn draw(canvas: &mut Canvas, app: &App) {
    let status = &app.status;
    let y = STATUS_BAR_H / 2;
    canvas.fill(Area::new(0, 0, WIDTH, STATUS_BAR_H), BLACK);
    canvas.text(&status.clock, 4, y, Font::Medium, Align::Left, WHITE);

    let low = status.battery <= LOW_BATTERY;
    let battery = format!("{}{}%", if low { "LOW " } else { "" }, status.battery);
    canvas.text(&battery, WIDTH - 4, y, Font::Medium, Align::Right, if low { RED } else { WHITE });

    let wifi = Link::new(app.wifi_enabled(), status.ssid.is_some());
    let bluetooth = Link::new(app.bluetooth_enabled(), matches!(status.phone, Phone::Connected(_)));
    let wifi_x = WIDTH - 4 - Font::Medium.width(&battery) - 6 - 13;
    wifi_icon(canvas, wifi_x, 1, wifi);
    bluetooth_icon(canvas, wifi_x - 6 - 7, 1, bluetooth);
}

#[derive(Clone, Copy, PartialEq)]
enum Link {
    Off,
    Waiting,
    Connected,
}

impl Link {
    fn new(on: bool, connected: bool) -> Self {
        match (on, connected) {
            (false, _) => Link::Off,
            (true, false) => Link::Waiting,
            (true, true) => Link::Connected,
        }
    }

    fn color(self, canvas: &Canvas) -> Color {
        match self {
            Link::Off => GREY,
            Link::Waiting => WHITE,
            Link::Connected => canvas.accent,
        }
    }
}

/// 13 x 11 pixels: a dot and three arcs, crossed out when off.
fn wifi_icon(canvas: &mut Canvas, x: i32, y: i32, link: Link) {
    let color = link.color(canvas);
    let (dot_x, dot_y) = (x + 6, y + 10);
    canvas.disc(dot_x, dot_y, 1, color);
    for radius in [3.0, 6.0, 9.0f32] {
        for degrees in (-45..=45).step_by(3) {
            let (sin, cos) = (degrees as f32).to_radians().sin_cos();
            canvas.pixel(dot_x + (radius * sin).round() as i32, dot_y - (radius * cos).round() as i32, color);
        }
    }
    if link == Link::Off {
        canvas.line(x, y, x + 12, y + 10, RED);
    }
}

/// 7 x 11 pixels: the Bluetooth rune, crossed out when off.
fn bluetooth_icon(canvas: &mut Canvas, x: i32, y: i32, link: Link) {
    let color = link.color(canvas);
    canvas.line(x + 3, y, x + 3, y + 10, color);
    canvas.line(x + 3, y, x + 6, y + 3, color);
    canvas.line(x + 6, y + 3, x, y + 8, color);
    canvas.line(x + 3, y + 10, x + 6, y + 7, color);
    canvas.line(x + 6, y + 7, x, y + 2, color);
    if link == Link::Off {
        canvas.line(x - 1, y, x + 7, y + 10, RED);
    }
}
