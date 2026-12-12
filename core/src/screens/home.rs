use super::{BluetoothPopup, SettingsPage, WifiPopup};
use crate::app::App;
use crate::ui::{
    Action, Align, Area, BLACK, Canvas, Event, Font, GREY, HEIGHT, Key, PAGE, STATUS_BAR_H, View, WHITE, WIDTH, widgets,
};

const PAGE_BAR_H: i32 = 16;
const FRAME: Area = Area::new(0, STATUS_BAR_H, WIDTH, HEIGHT - STATUS_BAR_H - PAGE_BAR_H);

/// A page on the page bar.
struct Page {
    digit: char,
    name: &'static str,
    description: &'static str, // at most 22 characters fit
    open: fn() -> Box<dyn View<App>>,
}

/// In the order of the page bar. To build a page, write a [`View`] for it and put it here instead of `blank`.
const PAGES: [Page; 10] = [
    Page { digit: '1', name: "hoard", description: "vault", open: blank },
    Page { digit: '2', name: "whiskers", description: "2FA", open: blank },
    Page { digit: '3', name: "scratchpad", description: "notes", open: blank },
    Page { digit: '4', name: "purr", description: "voice memos", open: blank },
    Page { digit: '5', name: "pawprints", description: "habits and checklists", open: blank },
    Page { digit: '6', name: "pounce", description: "focus timer", open: blank },
    Page { digit: '7', name: "kibble", description: "catagotchi", open: blank },
    Page { digit: '8', name: "yowl", description: "messenger", open: blank },
    Page { digit: '9', name: "meow", description: "pager", open: blank },
    Page { digit: '0', name: "groom", description: "settings", open: || Box::new(SettingsPage::default()) },
];

/// The main screen: pick a page with its digit or the arrows, Enter or BtnGO opens it. '-' opens Wi-Fi, '=' Bluetooth.
#[derive(Default)]
pub struct Home {
    selected: usize,
}

impl View<App> for Home {
    fn draw(&self, canvas: &mut Canvas, _app: &App) {
        let page = &PAGES[self.selected];
        let (x, y) = (FRAME.center_x(), FRAME.center_y());
        widgets::frame(canvas, FRAME);
        canvas.text("<", 12, y, Font::Normal, Align::Center, GREY);
        canvas.text(">", WIDTH - 12, y, Font::Normal, Align::Center, GREY);
        canvas.text(page.name, x, y - 10, Font::Title, Align::Center, WHITE);
        canvas.text(page.description, x, y + 20, Font::Normal, Align::Center, canvas.accent);

        let bar = Area::new(0, HEIGHT - PAGE_BAR_H, WIDTH, PAGE_BAR_H);
        canvas.fill(bar, BLACK);
        let cell = WIDTH / PAGES.len() as i32;
        for (i, page) in PAGES.iter().enumerate() {
            let (font, color) = if i == self.selected { (Font::MediumBold, canvas.accent) } else { (Font::Medium, GREY) };
            let x = i as i32 * cell + cell / 2;
            canvas.text(page.digit.encode_utf8(&mut [0; 4]), x, bar.center_y(), font, Align::Center, color);
        }
    }

    fn event(&mut self, event: Event, app: &mut App) -> Action<App> {
        let key = match event {
            Event::Key(key) => key.nav(),
            Event::Button => Key::Enter,
        };
        match key {
            Key::Enter => return Action::Open((PAGES[self.selected].open)()),
            Key::Char('-') => return Action::open(WifiPopup::new(app)),
            Key::Char('=') => return Action::open(BluetoothPopup::new(app)),
            Key::Left => self.selected = (self.selected + PAGES.len() - 1) % PAGES.len(),
            Key::Right => self.selected = (self.selected + 1) % PAGES.len(),
            Key::Char(c) => match PAGES.iter().position(|page| page.digit == c) {
                Some(page) => self.selected = page,
                None => return Action::None,
            },
            _ => return Action::None,
        }
        Action::Redraw
    }
}

/// Stands in for a page that does not exist yet.
struct Blank;

fn blank() -> Box<dyn View<App>> {
    Box::new(Blank)
}

impl View<App> for Blank {
    fn draw(&self, canvas: &mut Canvas, _app: &App) {
        widgets::page(canvas);
        canvas.text("not built yet", PAGE.center_x(), PAGE.center_y(), Font::Normal, Align::Center, GREY);
    }

    fn event(&mut self, event: Event, _app: &mut App) -> Action<App> {
        match event {
            Event::Key(key) if key == Key::Enter || key.is_back() => Action::Close,
            _ => Action::None,
        }
    }
}
