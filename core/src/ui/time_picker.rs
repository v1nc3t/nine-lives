use super::{Action, Align, Area, Canvas, Event, Font, Key, RED, View, WHITE, modal};

type Callback<C> = Box<dyn FnMut(u8, u8, &mut C)>;

/// Asks for a time of day: type the digits, left and right move, up and down (or BtnGO, up only) change the digit.
/// Enter runs `on_ok` with the hours and minutes, Backspace or ESC cancels.
pub struct TimePicker<C> {
    title: String,
    digits: [u8; 4], // HH MM
    cursor: usize,
    on_ok: Callback<C>,
}

impl<C> TimePicker<C> {
    pub fn new(title: &str, hours: u8, minutes: u8, on_ok: impl FnMut(u8, u8, &mut C) + 'static) -> Self {
        Self {
            title: title.into(),
            digits: [hours / 10, hours % 10, minutes / 10, minutes % 10],
            cursor: 0,
            on_ok: Box::new(on_ok),
        }
    }

    /// Hours and minutes, if there is such a time.
    fn time(&self) -> Option<(u8, u8)> {
        let [h1, h2, m1, m2] = self.digits;
        let (hours, minutes) = (h1 * 10 + h2, m1 * 10 + m2);
        (hours < 24 && minutes < 60).then_some((hours, minutes))
    }
}

impl<C> View<C> for TimePicker<C> {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        let [h1, h2, m1, m2] = self.digits;
        let text = format!("{h1}{h2}:{m1}{m2}");
        let color = if self.time().is_some() { WHITE } else { RED };
        let y = modal::BOX.y + 54;
        canvas.text(&text, modal::BOX.center_x(), y, Font::Title, Align::Center, color);

        // A line under the digit, past the ':' for the minutes
        let width = Font::Title.char_width();
        let slot = if self.cursor < 2 { self.cursor } else { self.cursor + 1 } as i32;
        let left = modal::BOX.center_x() - Font::Title.width(&text) / 2;
        canvas.fill(Area::new(left + slot * width, y + 16, width, 2), canvas.accent);
        modal::hint(canvas, "enter: save   esc: cancel");
    }

    fn event(&mut self, event: Event, ctx: &mut C) -> Action<C> {
        let key = match event {
            Event::Key(key) => key.nav(),
            Event::Button => Key::Up,
        };
        let digit = &mut self.digits[self.cursor];
        match key {
            Key::Enter => {
                let Some((hours, minutes)) = self.time() else { return Action::None };
                (self.on_ok)(hours, minutes, ctx);
                return Action::Close;
            }
            key if key.is_back() => return Action::Close,
            Key::Up => *digit = (*digit + 1) % 10,
            Key::Down => *digit = (*digit + 9) % 10,
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(3),
            Key::Char(c @ '0'..='9') => {
                *digit = c as u8 - b'0';
                self.cursor = (self.cursor + 1).min(3);
            }
            _ => return Action::None,
        }
        Action::Redraw
    }

    fn is_modal(&self) -> bool {
        true
    }
}
