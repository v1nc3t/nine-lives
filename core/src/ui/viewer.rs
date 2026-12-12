use super::{Action, Align, Area, Canvas, Event, Font, Key, View, WHITE, modal, widgets};

const LINE_H: i32 = 10;
const COLUMNS: usize = ((modal::BOX.w - 16) / 6) as usize;
const LINES: usize = ((modal::CONTENT.h - 4) / LINE_H) as usize;

/// Shows a longer text in a popup: up and down scroll a line, left and right a screen, the other keys of a popup close it.
pub struct TextViewer {
    title: String,
    lines: Vec<String>,
    top: usize,
}

impl TextViewer {
    pub fn new(title: &str, text: &str) -> Self {
        Self { title: title.into(), lines: wrap(text, COLUMNS), top: 0 }
    }
}

impl<C> View<C> for TextViewer {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        for (i, line) in self.lines[self.top..].iter().take(LINES).enumerate() {
            let y = modal::CONTENT.y + 8 + i as i32 * LINE_H;
            canvas.text(line, modal::BOX.x + 7, y, Font::Small, Align::Left, WHITE);
        }
        let inside = Area::new(modal::CONTENT.x, modal::CONTENT.y, modal::CONTENT.w, modal::CONTENT.h);
        widgets::scroll_bar(canvas, inside, self.top, LINES, self.lines.len());
    }

    fn event(&mut self, event: Event, _ctx: &mut C) -> Action<C> {
        let Event::Key(key) = event else { return Action::Close };
        let last = self.lines.len().saturating_sub(LINES);
        let top = match key.nav() {
            Key::Up => self.top.saturating_sub(1),
            Key::Down => (self.top + 1).min(last),
            Key::Left => self.top.saturating_sub(LINES),
            Key::Right => (self.top + LINES).min(last),
            Key::Enter | Key::Backspace | Key::Esc => return Action::Close,
            _ => return Action::None,
        };
        let changed = top != self.top;
        self.top = top;
        Action::redraw_if(changed)
    }

    fn is_modal(&self) -> bool {
        true
    }
}

/// Splits text into lines of at most `columns` characters.
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for line in text.lines() {
        // The font has no tabs and other control characters
        let chars: Vec<char> = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if chars.is_empty() {
            lines.push(String::new());
        }
        lines.extend(chars.chunks(columns).map(|part| part.iter().collect::<String>()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_keeps_empty_lines_and_adds_none() {
        assert_eq!(wrap("abcd\n\r\nab\tc", 4), ["abcd", "", "ab c"]);
        assert_eq!(wrap("abcdef\n", 4), ["abcd", "ef"]);
        assert_eq!(wrap("", 4), [] as [&str; 0]);
    }
}
