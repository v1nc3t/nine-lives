//! Draws the screens on the PC and saves them as pictures, to see a change without a Cardputer:
//! `cargo +stable pc-screens` from the top folder, then look in target/screens.

#[path = "../tests/common/mod.rs"]
mod common;

use std::fs::{self, File};
use std::path::Path;

use common::{Tester, empty_card};
use embedded_graphics::prelude::*;
use nine_lives_core::boot::BootAnimation;
use nine_lives_core::device::{Join, Phone};
use nine_lives_core::ui::{Canvas, Color, HEIGHT, Key, WIDTH};
use nine_lives_core::wifi::Found;

const SCALE: usize = 2;

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/screens");
    fs::create_dir_all(&folder).unwrap();
    let save = |name: &str, canvas: &Canvas| save(&folder.join(format!("{name}.png")), canvas);

    let mut canvas = Canvas::new();
    let mut boot = BootAnimation::new().unwrap();
    for _ in 0..30 {
        boot.next_frame(&mut canvas);
    }
    save("boot", &canvas);

    let card = empty_card("screenshots");
    fs::create_dir_all(card.join("recordings")).unwrap();
    fs::write(
        card.join("notes with a rather long name.txt"),
        "Feed the cat.\nThen feed it again, it will say it never got anything.\n".repeat(8),
    )
    .unwrap();
    fs::write(card.join("photo.jpg"), "x").unwrap();

    let mut t = Tester::new(Some(card));
    save("home", &t.canvas);
    t.text("3");
    save("home-scratchpad", &t.canvas);

    t.settings_row(1);
    save("settings", &t.canvas);
    t.keys(&[Key::Down; 12]);
    save("settings-scrolled", &t.canvas);
    t.keys(&[Key::Up; 7]);
    t.key(Key::Enter);
    t.text("25");
    save("set-time", &t.canvas);
    t.keys(&[Key::Esc, Key::Up]);

    t.key(Key::Enter);
    save("bluetooth-pairing", &t.canvas);
    t.state_mut().phone = Phone::Connected("A4:83:E7:12:34:56".into());
    t.run();
    save("bluetooth-connected", &t.canvas);
    t.keys(&[Key::Esc, Key::Esc]);

    t.key(Key::Char('-'));
    save("wifi-scanning", &t.canvas);
    let found = |ssid: &str, rssi, secured| Found { ssid: ssid.into(), rssi, secured };
    t.shell.app.remember_network(nine_lives_core::wifi::Network { ssid: "home".into(), password: "x".into() });
    t.state_mut().found = Some(vec![
        found("home", -50, true),
        found("cafe with free coffee", -60, false),
        found("neighbours", -70, true),
        found("printer", -80, false),
        found("far away", -85, true),
        found("further", -90, true),
    ]);
    t.run();
    save("wifi-list", &t.canvas);
    t.keys(&[Key::Down, Key::Down, Key::Enter]);
    t.text("correct horse battery staple");
    t.key(Key::Opt);
    save("wifi-password", &t.canvas);
    t.key(Key::Enter);
    let network = t.state().join.clone().unwrap().0;
    t.state_mut().join = Some((network, Join::Failed));
    t.run();
    save("wifi-failed", &t.canvas);
    t.key(Key::Tab);

    t.settings_row(17);
    t.key(Key::Enter);
    save("files", &t.canvas);
    t.keys(&[Key::Down, Key::Char('d')]);
    save("files-delete", &t.canvas);
    t.keys(&[Key::Esc, Key::Down, Key::Down, Key::Enter]);
    save("files-preview", &t.canvas);
    t.keys(&[Key::Esc, Key::Char('r')]);
    save("files-rename", &t.canvas);
    t.keys(&[Key::Esc, Key::Esc]);

    t.state_mut().card = None;
    t.state_mut().mounted = false;
    t.shell.app.battery = 9;
    t.key(Key::Enter);
    save("files-no-card", &t.canvas);
    println!("saved in target/screens");
}

fn save(path: &Path, canvas: &Canvas) {
    let width = WIDTH as usize;
    let mut bytes = Vec::new();
    for row in canvas.pixels().chunks(width) {
        let line: Vec<u8> = row.iter().flat_map(|&pixel| std::iter::repeat_n(to_bytes(pixel), SCALE)).flatten().collect();
        (0..SCALE).for_each(|_| bytes.extend(&line));
    }
    let file = File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, (width * SCALE) as u32, (HEIGHT as usize * SCALE) as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

fn to_bytes(pixel: Color) -> [u8; 3] {
    [pixel.r() << 3 | pixel.r() >> 2, pixel.g() << 2 | pixel.g() >> 4, pixel.b() << 3 | pixel.b() >> 2]
}
