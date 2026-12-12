use super::{Align, Area, BLACK, Canvas, Font, Key, WHITE};

const FONT: Font = Font::Normal;
const MARGIN: i32 = 4;

/// A box to type one line of text in.
///  - fn + , and / move the cursor, fn + ; and . jump to the start and the end
///  - backspace deletes before the cursor, fn + backspace after it
///  - opt shows or hides the text, if it was made with [`masked`](TextField::masked)
pub struct TextField {
    area: Area,
    text: Vec<char>, // characters, not a String: the cursor counts characters
    max: usize,
    cursor: usize,
    first: usize, // first character shown, when the text is wider than the box
    secret: bool,
    hidden: bool,
}

impl TextField {
    pub fn new(area: Area, max: usize) -> Self {
        Self { area, text: Vec::new(), max, cursor: 0, first: 0, secret: false, hidden: false }
    }

    /// Starts with this text, the cursor at its end.
    pub fn with_text(mut self, text: &str) -> Self {
        self.text = text.chars().collect();
        self.cursor = self.text.len();
        self.scroll();
        self
    }

    /// Shows '*' instead of the text until opt is pressed, for passwords.
    pub fn masked(mut self) -> Self {
        self.secret = true;
        self.hidden = true;
        self
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Types, deletes or moves the cursor. True if something changed. Enter and ESC are left to the view.
    pub fn key(&mut self, key: Key) -> bool {
        let before = (self.text.len(), self.cursor, self.hidden);
        match key {
            Key::Char(c) if self.text.len() < self.max => {
                self.text.insert(self.cursor, c);
                self.cursor += 1;
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
            }
            Key::Delete if self.cursor < self.text.len() => {
                self.text.remove(self.cursor);
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.text.len()),
            Key::Up => self.cursor = 0,
            Key::Down => self.cursor = self.text.len(),
            Key::Opt if self.secret => self.hidden = !self.hidden,
            _ => {}
        }
        self.scroll();
        before != (self.text.len(), self.cursor, self.hidden)
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        canvas.fill(self.area, BLACK);
        canvas.outline(self.area, WHITE);
        let shown: String =
            self.text[self.first..].iter().take(self.visible()).map(|&c| if self.hidden { '*' } else { c }).collect();
        let x = self.area.x + MARGIN;
        canvas.text(&shown, x, self.area.center_y(), FONT, Align::Left, WHITE);
        let cursor_x = x + (self.cursor - self.first) as i32 * FONT.char_width();
        canvas.fill(Area::new(cursor_x, self.area.y + 3, 2, self.area.h - 6), canvas.accent);
    }

    /// How many characters fit in the box.
    fn visible(&self) -> usize {
        ((self.area.w - 2 * MARGIN) / FONT.char_width()) as usize
    }

    /// Scrolls just enough to keep the cursor in the box.
    fn scroll(&mut self) {
        let first = (self.cursor + 1).saturating_sub(self.visible());
        self.first = self.first.clamp(first, self.cursor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> TextField {
        TextField::new(Area::new(0, 0, 98, 24), 20).with_text(text) // 10 characters wide
    }

    fn press(field: &mut TextField, keys: &[Key]) {
        for &key in keys {
            field.key(key);
        }
    }

    #[test]
    fn edits_at_the_cursor() {
        let mut f = field("cat");
        press(&mut f, &[Key::Left, Key::Char('r')]);
        assert_eq!(f.text(), "cart");
        press(&mut f, &[Key::Up, Key::Delete, Key::Char('p')]);
        assert_eq!(f.text(), "part");
        press(&mut f, &[Key::Down, Key::Backspace]);
        assert_eq!(f.text(), "par");
        assert!(!f.key(Key::Right), "already at the end");
    }

    #[test]
    fn stops_at_its_longest() {
        let mut f = field("12345678901234567890");
        assert!(!f.key(Key::Char('x')));
        assert_eq!(f.text().len(), 20);
    }

    #[test]
    fn scrolls_with_the_cursor_and_takes_any_letter() {
        let mut f = field("éèàüö-long-name");
        assert_eq!(f.first, 6);
        press(&mut f, &[Key::Left; 3]);
        assert_eq!(f.first, 6, "the cursor moves before the text does");
        press(&mut f, &[Key::Up, Key::Delete]);
        assert_eq!((f.first, f.text().as_str()), (0, "èàüö-long-name"));
    }

    #[test]
    fn opt_only_shows_a_secret() {
        assert!(!field("a").key(Key::Opt));
        assert!(field("a").masked().key(Key::Opt));
    }
}
