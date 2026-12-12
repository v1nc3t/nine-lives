# nine lives

Firmware for the M5Stack Cardputer (ESP32-S3), written in Rust on ESP-IDF (std), with the [cardputer-rs](../cardputer-rs) board library. See [PLAN.md](PLAN.md) for the roadmap.

The C++ (PlatformIO/Arduino) version is on the `main` branch. Read a file from it with `git show main:src/core/theme.cpp`.

## Setup

1. Install Rust with [rustup](https://rustup.rs), then the ESP32 toolchain and tools:
   ```bash
   cargo install espup espflash ldproxy
   espup install          # installs the "esp" toolchain (Xtensa); rust-toolchain.toml selects it
   ```
2. Clone [cardputer-rs](https://github.com/v1nc3t/cardputer-rs) next to this repo (`Cargo.toml` uses `../cardputer-rs/cardputer-idf`).
3. On Linux, your user needs serial access: add yourself to the `dialout` group (`sudo usermod -aG dialout $USER`), then log out and back in.

## Build and flash

```bash
cargo build              # compile (the first build compiles ESP-IDF: 10–30 minutes)
cargo run                # compile, flash to the Cardputer and open the serial monitor
```

In the monitor, Ctrl+R resets the device and Ctrl+C exits.

1. Connect the Cardputer to your computer with a USB-C cable.
2. If it is not detected, or flashing fails, put it in download mode: hold the **G0** button (side of the device) while plugging in the cable, then release G0.
3. Press reset to run the new firmware. After a flash in download mode you may need to replug the cable.

## Files

The code is in two crates:

- `core/`: the screens, the UI framework and the logic, without any hardware code. It also runs on a PC, so it can be tested without a Cardputer.
  - `core/src/ui/`: the UI framework (see below).
  - `core/src/screens/`: the screens. To build a new page, write a view for it and put it in `PAGES` in `home.rs`.
  - `src/modules/theme.rs`: the color themes. It belongs to this crate too; `core/src/lib.rs` points to it.
  - `core/src/device.rs`: the `Device` trait, all that the screens need from the hardware.
- `src/`: the firmware, only hardware code.
  - `main.rs`: the main loop. `board.rs`: the `Device` trait for the Cardputer, with `wifi.rs`, `bluetooth.rs`, `sd.rs` and `flash.rs` behind it.
  - `input.rs`: keyboard and BtnGO. `waker.rs`: lets the main task sleep until something happens. `power.rs`: light sleep, sleep screen, deep sleep.

And the settings of the build:

- `sdkconfig.defaults`: ESP-IDF settings (stack sizes, USB console, Bluetooth, power saving). Changes apply after `cargo clean`.
- `partitions.csv`: the flash layout, written by espflash when flashing.
- `.cargo/config.toml`: the target chip, the linker and the flash command.

## Test on the PC

```bash
cargo +stable pc-test       # runs the tests of core/
cargo +stable pc-screens    # draws the screens and saves them as pictures in target/screens
```

## UI framework

Every screen and popup is a `View` (`core/src/ui/mod.rs`). Open views are on a stack: the top one gets the keys, and a popup (`is_modal`) is drawn over the view under it. A view never opens or closes another one itself, it returns an `Action` that says what should happen.

```rust
struct Hello;

impl View<App> for Hello {
    fn draw(&self, canvas: &mut Canvas, _app: &App) {
        widgets::page(canvas);
        canvas.text("hello", PAGE.center_x(), PAGE.center_y(), Font::Normal, Align::Center, canvas.accent);
    }

    fn event(&mut self, event: Event, _app: &mut App) -> Action<App> {
        match event {
            Event::Key(Key::Enter) => Action::open(Alert::new("hello", "it works")),
            Event::Key(key) if key.is_back() => Action::Close,
            _ => Action::None,
        }
    }
}
```

Parts to build with:

| Part | What it is |
|---|---|
| `Alert`, `Confirm`, `Prompt`, `Busy`, `TimePicker`, `TextViewer` | ready-made popups: a message, a question, a line of text, "please wait", a time, a text to scroll |
| `modal` | frame, message and hint line for your own popup |
| `List` | a scrolling list with a selected row; you draw the rows |
| `TextField` | a line of text to edit, or a password |
| `widgets` | frame, label, value with arrows, level bar, scroll bar |
| `Canvas` | text, lines and areas. Only rows that changed are sent to the screen, so nothing flickers |

## Battery

Nothing polls in the main loop. The main task waits until a timer, a radio or a key wakes it, and while nothing runs the chip goes into light sleep by itself (not while a computer is connected over USB: that would cut the connection). The keyboard is looked at by a timer interrupt, every 20 ms, or 80 ms while the screen sleeps: the Cardputer's keys are behind a decoder that shows one row at a time, so they can't cause interrupts themselves.

## Boot animation

`assets/boot.gif` is the boot animation (240x135, the screen size; keep it under about 500 KB). To make a new one from any video or GIF:

```bash
ffmpeg -i input.gif -vf "fps=15,scale=240:135:flags=lanczos,split[a][b];[a]palettegen=max_colors=64:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" -loop -1 assets/boot.gif
```

`-loop -1` plays it once. Lower `fps` or `max_colors` to shrink the file.

## Troubleshooting

- **No serial port shown:** use a data USB-C cable (not charge-only) and try download mode (hold G0 while connecting).
- **Permission denied on `/dev/ttyACM0`:** you are not in the `dialout` group (see Setup).
- **Upload works but nothing runs:** press the reset button once.
