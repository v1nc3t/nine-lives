//! The box every popup is drawn in, and the text that goes in it.

use super::{Align, Area, Canvas, Color, Font, GREY, LIGHT_GREY, STATUS_BAR_H, WHITE, widgets};

/// The popup's box.
pub const BOX: Area = Area::new(10, STATUS_BAR_H + 5, 220, 110);
/// The space under its title.
pub const CONTENT: Area = Area::new(BOX.x + 1, BOX.y + 23, BOX.w - 2, BOX.h - 24);

const TITLE_MAX: usize = 20;

/// An empty popup with a title and a line under it.
pub fn frame(canvas: &mut Canvas, title: &str) {
    widgets::frame(canvas, BOX);
    canvas.text(&widgets::fit(title, TITLE_MAX), BOX.center_x(), BOX.y + 11, Font::Normal, Align::Center, WHITE);
    canvas.fill(Area::new(BOX.x + 4, BOX.y + 21, BOX.w - 8, 1), GREY);
}

/// The main line of a popup. `y` counts from the top of the box.
pub fn message(canvas: &mut Canvas, y: i32, text: &str, color: Color) {
    const MAX: usize = 23;
    canvas.text(&widgets::fit(text, MAX), BOX.center_x(), BOX.y + y, Font::Normal, Align::Center, color);
}

/// A small line of text. `y` counts from the top of the box.
pub fn detail(canvas: &mut Canvas, y: i32, text: &str, color: Color) {
    canvas.text(text, BOX.center_x(), BOX.y + y, Font::Small, Align::Center, color);
}

/// The keys that work in the popup, on its last line.
pub fn hint(canvas: &mut Canvas, text: &str) {
    detail(canvas, BOX.h - 10, text, LIGHT_GREY);
}
