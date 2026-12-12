//! Color themes. The accent color is used for frames, the selected row, the cursor and the page bar.
//! Part of `nine-lives-core` (see core/src/lib.rs), so it has no hardware code and also runs on a PC.

use crate::ui::{Color, rgb};

pub struct Theme {
    /// Shown in settings.
    pub name: &'static str,
    /// 0xRRGGBB
    pub color: u32,
    /// The LED color the theme switches to: a name from `LED_COLORS` in settings.rs.
    pub led_color: &'static str,
}

impl Theme {
    /// The color, ready for the screen.
    pub fn accent(&self) -> Color {
        rgb(self.color)
    }
}

/// Add a theme here and it shows up in settings by itself. The first one is the default.
pub const THEMES: &[Theme] = &[
    Theme { name: "green", color: 0x00FF00, led_color: "green" },
    Theme { name: "cyan", color: 0x00FFFF, led_color: "cyan" },
    Theme { name: "blue", color: 0x2080FF, led_color: "blue" },
    Theme { name: "purple", color: 0x8000FF, led_color: "purple" },
    Theme { name: "pink", color: 0xFF40A0, led_color: "pink" },
    Theme { name: "red", color: 0xFF0000, led_color: "red" },
    Theme { name: "orange", color: 0xFF8000, led_color: "orange" },
    Theme { name: "yellow", color: 0xFFD000, led_color: "yellow" },
    Theme { name: "white", color: 0xFFFFFF, led_color: "white" },
];

pub fn theme_count() -> usize {
    THEMES.len()
}
