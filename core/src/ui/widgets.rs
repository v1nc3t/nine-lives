//! Parts of a page. Rows take the row's [`Area`], as [`super::List::draw`] hands it out.

use super::{Align, Area, BLACK, Canvas, Color, Font, GREY, PAGE, ROW_H, WHITE};

const MARGIN: i32 = 8;

/// Empties a page and draws the frame around it.
pub fn frame(canvas: &mut Canvas, area: Area) {
    canvas.fill(area, BLACK);
    canvas.outline(area, canvas.accent);
}

/// An empty page with the back row ('<') every page starts with.
pub fn page(canvas: &mut Canvas) {
    frame(canvas, PAGE);
    label(canvas, Area::new(PAGE.x, PAGE.y, PAGE.w, ROW_H), "<");
}

/// Text at the start of a row.
pub fn label(canvas: &mut Canvas, row: Area, text: &str) {
    canvas.text(text, row.x + MARGIN, row.center_y(), Font::Normal, Align::Left, WHITE);
}

/// Text at the end of a row.
pub fn text_right(canvas: &mut Canvas, row: Area, text: &str) {
    canvas.text(text, row.right() - MARGIN, row.center_y(), Font::Normal, Align::Right, WHITE);
}

/// A value to change with left and right, as `< value >` at the end of a row. The arrows stay put whatever the value is.
pub fn value(canvas: &mut Canvas, row: Area, text: &str, color: Color) {
    const VALUE_W: i32 = 104; // the widest value ("UTC+10:30") and the arrows
    let right = row.right() - MARGIN;
    let y = row.center_y();
    canvas.text("<", right - VALUE_W, y, Font::Normal, Align::Left, WHITE);
    canvas.text(">", right, y, Font::Normal, Align::Right, WHITE);
    canvas.text(text, right - VALUE_W / 2, y, Font::Normal, Align::Center, color);
}

/// A bar of `max` blocks with `level` of them lit, at the end of a row.
pub fn level(canvas: &mut Canvas, row: Area, level: u8, max: u8) {
    const BLOCK_W: i32 = 10;
    const GAP: i32 = 2;
    let left = row.right() - MARGIN - (max as i32 * (BLOCK_W + GAP) - GAP);
    for i in 0..max {
        let block = Area::new(left + i as i32 * (BLOCK_W + GAP), row.y + 5, BLOCK_W, row.h - 10);
        canvas.fill(block, if i < level { WHITE } else { GREY });
    }
}

/// A thin bar on the right edge of `area` for a list of `count` rows, `visible` of them in view from row `top`. Nothing if they all fit.
pub fn scroll_bar(canvas: &mut Canvas, area: Area, top: usize, visible: usize, count: usize) {
    if count <= visible {
        return;
    }
    let track = Area::new(area.right() - 3, area.y + 2, 2, area.h - 4);
    let thumb_h = (track.h * visible as i32 / count as i32).max(4);
    let thumb_y = track.y + (track.h - thumb_h) * top as i32 / (count - visible) as i32;
    canvas.fill(track, GREY);
    canvas.fill(Area::new(track.x, thumb_y, track.w, thumb_h), canvas.accent);
}

/// The text, or its start and ".." if it is longer than `max` characters.
pub fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max.saturating_sub(2)).collect();
    short.push_str("..");
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_cuts_only_long_text() {
        assert_eq!(fit("notes.txt", 9), "notes.txt");
        assert_eq!(fit("notes2.txt", 9), "notes2...");
        assert_eq!(fit("ééééé", 4), "éé..", "counts characters, not bytes");
    }
}
