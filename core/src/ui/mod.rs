//! A small UI framework. It knows nothing about the app, so any screen can use it.
//!
//! - A [`View`] is one screen or one popup: it draws itself and answers keys.
//! - [`Ui`] keeps the open views on a stack. The top one gets the keys; a view opens or closes others by returning an [`Action`].
//! - Ready-made popups: [`Alert`], [`Confirm`], [`Prompt`], [`Busy`], [`TextViewer`] and [`TimePicker`].
//! - Parts to build views from: [`List`], [`TextField`], [`widgets`] and [`modal`].
//!
//! `C` is the context: whatever the app wants its views to share (here it is [`crate::app::App`]).

mod canvas;
mod dialogs;
mod keys;
mod list;
pub mod modal;
mod text_field;
mod time_picker;
mod viewer;
pub mod widgets;

pub use canvas::*;
pub use dialogs::{Alert, Busy, Confirm, Prompt};
pub use keys::{Event, Key, KeyTracker};
pub use list::List;
pub use text_field::TextField;
pub use time_picker::TimePicker;
pub use viewer::{TextViewer, wrap};

/// Height of the status bar, which every screen leaves free at the top.
pub const STATUS_BAR_H: i32 = 14;
/// Height of one row of text on a page.
pub const ROW_H: i32 = 20;
/// Everything under the status bar.
pub const PAGE: Area = Area::new(0, STATUS_BAR_H, WIDTH, HEIGHT - STATUS_BAR_H);

/// One screen or popup.
pub trait View<C> {
    /// Paints the view. It may not change anything: what is drawn depends only on the view and the context.
    fn draw(&self, canvas: &mut Canvas, ctx: &C);

    /// A key or the button was pressed while this view was on top.
    fn event(&mut self, event: Event, ctx: &mut C) -> Action<C>;

    /// For things that happen without a key. Called while this view is on top: after every key and every drawing, when
    /// the hardware has news, and once a minute. Not all the time: the device sleeps in between.
    fn tick(&mut self, _ctx: &mut C) -> Action<C> {
        Action::None
    }

    /// A modal is drawn on top of the view under it instead of replacing it.
    fn is_modal(&self) -> bool {
        false
    }

    /// The view is being closed: the place to clean up.
    fn closed(&mut self, _ctx: &mut C) {}

    /// The view on top of this one closed, with a value if it ended with [`Action::Return`].
    fn resumed(&mut self, _value: Option<String>, _ctx: &mut C) {}
}

/// What a view wants to happen after a key or a tick.
pub enum Action<C> {
    /// Nothing changed.
    None,
    /// Something changed: draw again.
    Redraw,
    /// Open a view on top of this one.
    Open(Box<dyn View<C>>),
    /// Close this view and open another in its place.
    Replace(Box<dyn View<C>>),
    /// Close this view.
    Close,
    /// Close this view and hand a value to the one under it.
    Return(String),
}

impl<C> Action<C> {
    /// Shorthand for `Action::Open(Box::new(view))`.
    pub fn open(view: impl View<C> + 'static) -> Self {
        Action::Open(Box::new(view))
    }

    /// Shorthand for `Action::Replace(Box::new(view))`.
    pub fn replace(view: impl View<C> + 'static) -> Self {
        Action::Replace(Box::new(view))
    }

    /// `Redraw` if something changed, else `None`.
    pub fn redraw_if(changed: bool) -> Self {
        if changed { Action::Redraw } else { Action::None }
    }
}

/// The stack of open views.
pub struct Ui<C> {
    stack: Vec<Box<dyn View<C>>>, // never empty: the root view can't be closed
    dirty: bool,
}

impl<C> Ui<C> {
    pub fn new(root: impl View<C> + 'static) -> Self {
        Self { stack: vec![Box::new(root)], dirty: true }
    }

    pub fn event(&mut self, event: Event, ctx: &mut C) {
        let action = self.top().event(event, ctx);
        self.run(action, ctx);
    }

    pub fn tick(&mut self, ctx: &mut C) {
        let action = self.top().tick(ctx);
        self.run(action, ctx);
    }

    /// Asks for a redraw, for a change the views did not see.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// Draws if something changed since the last time. Returns whether it did.
    pub fn draw(&mut self, canvas: &mut Canvas, ctx: &C) -> bool {
        if !std::mem::take(&mut self.dirty) {
            return false;
        }
        // Start at the topmost full screen; everything above it is a modal
        let first = self.stack.iter().rposition(|view| !view.is_modal()).unwrap_or(0);
        for view in &self.stack[first..] {
            view.draw(canvas, ctx);
        }
        true
    }

    fn top(&mut self) -> &mut Box<dyn View<C>> {
        self.stack.last_mut().expect("the root view is never closed")
    }

    fn run(&mut self, action: Action<C>, ctx: &mut C) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Open(view) => self.stack.push(view),
            Action::Replace(view) => {
                self.pop(ctx);
                self.stack.push(view);
            }
            Action::Close => self.close(None, ctx),
            Action::Return(value) => self.close(Some(value), ctx),
        }
        self.dirty = true;
    }

    fn close(&mut self, value: Option<String>, ctx: &mut C) {
        if self.pop(ctx) {
            self.top().resumed(value, ctx);
        }
    }

    fn pop(&mut self, ctx: &mut C) -> bool {
        if self.stack.len() == 1 {
            return false;
        }
        if let Some(mut view) = self.stack.pop() {
            view.closed(ctx);
        }
        true
    }
}
