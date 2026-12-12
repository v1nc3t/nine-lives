//! Popups for common questions. Each is a [`View`]: open it with [`Action::open`].

use super::{Action, Area, Canvas, Color, Event, Key, LIGHT_GREY, RED, TextField, View, WHITE, modal};

type Callback<C> = Box<dyn FnMut(&mut C) -> Action<C>>;
type TextCallback<C> = Box<dyn FnMut(String, &mut C) -> Action<C>>;

/// Shows a message until any key is pressed.
pub struct Alert {
    title: String,
    message: String,
    color: Color,
}

impl Alert {
    pub fn new(title: &str, message: &str) -> Self {
        Self { title: title.into(), message: message.into(), color: WHITE }
    }

    /// The same, with the message in red.
    pub fn error(message: &str) -> Self {
        Self { color: RED, ..Self::new("error", message) }
    }
}

impl<C> View<C> for Alert {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        modal::message(canvas, 55, &self.message, self.color);
        modal::hint(canvas, "any key: close");
    }

    fn event(&mut self, _event: Event, _ctx: &mut C) -> Action<C> {
        Action::Close
    }

    fn is_modal(&self) -> bool {
        true
    }
}

/// Asks before doing something: Enter runs `on_ok`, ESC or Backspace cancels. BtnGO does nothing, so a bump of it can't say yes.
pub struct Confirm<C> {
    title: String,
    message: String,
    color: Color,
    warning: String,
    detail: String,
    hint: String,
    on_ok: Callback<C>,
}

impl<C> Confirm<C> {
    /// `verb` names what Enter does, e.g. "delete".
    pub fn new(title: &str, message: &str, verb: &str, on_ok: impl FnMut(&mut C) -> Action<C> + 'static) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            color: WHITE,
            warning: String::new(),
            detail: String::new(),
            hint: format!("enter: {verb}   esc: cancel"),
            on_ok: Box::new(on_ok),
        }
    }

    /// The color of the message, white if not set.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// A small red line under the message.
    pub fn warning(mut self, text: &str) -> Self {
        self.warning = text.into();
        self
    }

    /// A small grey line under that.
    pub fn detail(mut self, text: &str) -> Self {
        self.detail = text.into();
        self
    }
}

impl<C> View<C> for Confirm<C> {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        modal::message(canvas, 40, &self.message, self.color);
        modal::detail(canvas, 60, &self.warning, RED);
        modal::detail(canvas, 74, &self.detail, LIGHT_GREY);
        modal::hint(canvas, &self.hint);
    }

    fn event(&mut self, event: Event, ctx: &mut C) -> Action<C> {
        match event {
            Event::Key(Key::Enter) => (self.on_ok)(ctx),
            Event::Key(key) if key.is_back() => Action::Close,
            _ => Action::None,
        }
    }

    fn is_modal(&self) -> bool {
        true
    }
}

/// Asks for a line of text: Enter runs `on_ok` with it, fn + ` cancels (Backspace deletes a letter here).
pub struct Prompt<C> {
    title: String,
    field: TextField,
    on_ok: TextCallback<C>,
}

impl<C> Prompt<C> {
    const FIELD: Area = Area::new(modal::BOX.x + 8, modal::BOX.y + 34, modal::BOX.w - 16, 24);

    pub fn new(title: &str, text: &str, max: usize, on_ok: impl FnMut(String, &mut C) -> Action<C> + 'static) -> Self {
        Self { title: title.into(), field: TextField::new(Self::FIELD, max).with_text(text), on_ok: Box::new(on_ok) }
    }
}

impl<C> View<C> for Prompt<C> {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        self.field.draw(canvas);
        modal::detail(canvas, 76, "enter: save", LIGHT_GREY);
        modal::detail(canvas, 90, "fn+`: cancel", LIGHT_GREY);
    }

    fn event(&mut self, event: Event, ctx: &mut C) -> Action<C> {
        match event {
            Event::Key(Key::Esc) => Action::Close,
            Event::Key(Key::Enter) => (self.on_ok)(self.field.text(), ctx),
            Event::Key(key) => Action::redraw_if(self.field.key(key)),
            Event::Button => Action::None,
        }
    }

    fn is_modal(&self) -> bool {
        true
    }
}

/// Shows a message while `work` runs, which may take a while and blocks everything else.
pub struct Busy<C> {
    title: String,
    message: String,
    shown: bool,
    work: Callback<C>,
}

impl<C> Busy<C> {
    /// `work` says what happens when it is done: it must close or replace this popup, or it runs again.
    pub fn new(title: &str, message: &str, work: impl FnMut(&mut C) -> Action<C> + 'static) -> Self {
        Self { title: title.into(), message: message.into(), shown: false, work: Box::new(work) }
    }
}

impl<C> View<C> for Busy<C> {
    fn draw(&self, canvas: &mut Canvas, _ctx: &C) {
        modal::frame(canvas, &self.title);
        modal::message(canvas, 55, &self.message, WHITE);
    }

    fn event(&mut self, _event: Event, _ctx: &mut C) -> Action<C> {
        Action::None
    }

    fn tick(&mut self, ctx: &mut C) -> Action<C> {
        // The first tick comes before the first draw: let the message show before the work starts
        if !self.shown {
            self.shown = true;
            return Action::None;
        }
        (self.work)(ctx)
    }

    fn is_modal(&self) -> bool {
        true
    }
}
