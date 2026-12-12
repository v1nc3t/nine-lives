//! Ties the app and its screens together. The firmware feeds it keys, and shows the canvas it draws on.
//!
//! Nothing here runs by itself: the firmware calls [`Shell::tick`] when something happened (a key, news from a radio) or when the
//! time from [`Shell::next_tick`] has passed, and sleeps otherwise.

use crate::app::App;
use crate::screens::{Home, status_bar};
use crate::ui::{Canvas, Event, Ui};

pub struct Shell {
    pub app: App,
    ui: Ui<App>,
}

impl Shell {
    pub fn new(app: App) -> Self {
        Self { app, ui: Ui::new(Home::default()) }
    }

    pub fn event(&mut self, event: Event) {
        self.ui.event(event, &mut self.app);
    }

    pub fn tick(&mut self) {
        self.app.device.update();
        self.app.sync_phone_time();
        self.ui.tick(&mut self.app);
        if self.app.refresh() {
            self.ui.invalidate();
        }
    }

    /// In how many ms to call `tick` again if nothing happens before that. After `draw` has drawn something, call it at once.
    pub fn next_tick(&self) -> u32 {
        let minute = self.app.next_minute();
        self.app.device.next_update().map_or(minute, |update| update.min(minute))
    }

    /// Draws if something changed. Returns whether it did.
    pub fn draw(&mut self, canvas: &mut Canvas) -> bool {
        canvas.accent = self.app.settings.accent();
        let drawn = self.ui.draw(canvas, &self.app);
        if drawn {
            status_bar::draw(canvas, &self.app);
        }
        drawn
    }

    /// Draws everything again next time, after something else used the screen.
    pub fn invalidate(&mut self) {
        self.ui.invalidate();
    }
}
