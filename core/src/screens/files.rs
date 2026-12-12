use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::ui::{
    Action, Alert, Align, Area, Busy, Canvas, Confirm, DARK_GREY, Event, Font, GREY, HEIGHT, Key, LIGHT_GREY, List, PAGE, Prompt,
    RED, ROW_H, TextViewer, View, WHITE, WIDTH, widgets,
};

const MAX_ENTRIES: usize = 200; // keeps a huge folder from filling the RAM
const PREVIEW_MAX: u64 = 4096;
const NAME_MAX: usize = 120;
const PATH_BAR_H: i32 = 14;
const LIST: Area = Area::new(0, PAGE.y + PATH_BAR_H, WIDTH, HEIGHT - PAGE.y - PATH_BAR_H);

/// The SD card's files, opened from the sd card row in settings. Enter or BtnGO opens a folder or previews a text file,
/// D deletes and R renames the selected one, Backspace and ESC go up a folder.
pub struct Files {
    path: Vec<String>, // the folders from the top of the card down to the open one
    entries: Vec<Entry>,
    more: bool,   // the folder has more than MAX_ENTRIES
    failed: bool, // the card is missing or can't be read
    list: List,   // row 0 is the back row, then the entries, then the note
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    is_file: bool, // first, so that sorting puts the folders first
    sort_name: String,
    name: String,
}

impl Entry {
    fn label(&self) -> String {
        if self.is_file { self.name.clone() } else { format!("{}/", self.name) }
    }

    fn can_open(&self) -> bool {
        !self.is_file || [".txt", ".md", ".conf"].iter().any(|end| self.sort_name.ends_with(end))
    }
}

impl Files {
    pub fn new(app: &mut App) -> Self {
        let mut files =
            Self { path: Vec::new(), entries: Vec::new(), more: false, failed: false, list: List::new(LIST, ROW_H).pinned(1) };
        files.load(app);
        files
    }

    /// Where the open folder is, or None without a card.
    fn folder(&self, app: &App) -> Option<PathBuf> {
        let mut folder = app.device.sd_root()?;
        folder.extend(&self.path);
        Some(folder)
    }

    /// Lists the open folder again, mounting the card first if needed.
    fn load(&mut self, app: &mut App) {
        self.entries.clear();
        self.more = false;
        self.failed = !app.device.sd_mount();
        let Some(folder) = self.folder(app) else { return self.failed = true };
        match read_folder(&folder) {
            Ok((entries, more)) => {
                self.entries = entries;
                self.more = more;
            }
            Err(_) => {
                self.failed = true;
                app.device.sd_unmount();
            }
        }
        self.list.select(self.list.selected(), self.rows());
    }

    fn enter(&mut self, folder: String, app: &mut App) {
        self.path.push(folder);
        self.list.select(0, 1);
        self.load(app);
    }

    /// Up one folder, with the one we came from selected; from the top one back to settings.
    fn up(&mut self, app: &mut App) -> Action<App> {
        if self.failed {
            return Action::Close;
        }
        let Some(left) = self.path.pop() else { return Action::Close };
        self.list.select(0, 1);
        self.load(app);
        self.select_name(&left);
        Action::Redraw
    }

    fn select_name(&mut self, name: &str) {
        if let Some(entry) = self.entries.iter().position(|entry| entry.name == name) {
            self.list.select(entry + 1, self.rows());
        }
    }

    fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.list.selected().checked_sub(1)?)
    }

    /// Why the list ends, or is empty.
    fn note(&self) -> Option<&'static str> {
        if self.more {
            Some("more files not shown")
        } else if self.entries.is_empty() {
            Some("empty")
        } else {
            None
        }
    }

    fn rows(&self) -> usize {
        1 + self.entries.len() + self.note().is_some() as usize
    }

    /// Enter or BtnGO.
    fn activate(&mut self, app: &mut App) -> Action<App> {
        if self.failed {
            self.path.clear();
            self.load(app);
            return Action::Redraw;
        }
        if self.list.selected() == 0 {
            return self.up(app);
        }
        let Some(entry) = self.selected().cloned() else { return Action::None };
        if !entry.can_open() {
            return Action::None;
        }
        if !entry.is_file {
            self.enter(entry.name, app);
            return Action::Redraw;
        }
        let Some(folder) = self.folder(app) else { return Action::None };
        match preview(&folder.join(&entry.name)) {
            Ok(text) => Action::open(TextViewer::new(&entry.name, &text)),
            Err(_) => Action::open(Alert::error("couldn't read it")), // closing it lists the folder again, which finds out about the card
        }
    }

    fn delete(&self, app: &App) -> Action<App> {
        let (Some(entry), Some(folder)) = (self.selected(), self.folder(app)) else { return Action::None };
        let path = folder.join(&entry.name);
        let confirm = Confirm::new("delete?", &entry.label(), "delete", move |_| {
            let path = path.clone();
            // A folder with many files takes a while
            Action::replace(Busy::new("delete", "deleting...", move |_| match remove(&path) {
                Ok(()) => Action::Close,
                Err(_) => Action::replace(Alert::error("couldn't delete")),
            }))
        });
        let confirm = confirm.detail("it can't be undone");
        Action::open(if entry.is_file { confirm } else { confirm.color(app.settings.accent()).warning("and everything in it") })
    }

    fn rename(&self, app: &App) -> Action<App> {
        let (Some(entry), Some(folder)) = (self.selected(), self.folder(app)) else { return Action::None };
        let old = entry.name.clone();
        Action::open(Prompt::new("rename", &entry.name, NAME_MAX, move |new, _| {
            if new == old {
                return Action::Close;
            }
            // A name that is taken is refused: the card's file system could lose that file. It sees "a" and "A" as the same name.
            let (from, to) = (folder.join(&old), folder.join(&new));
            let allowed = !new.trim().is_empty() && !new.starts_with('.') && !new.contains(['/', '\\']) && !to.exists();
            if allowed && fs::rename(from, to).is_ok() {
                Action::Return(new)
            } else {
                Action::replace(Alert::error("couldn't rename"))
            }
        }))
    }
}

impl View<App> for Files {
    fn draw(&self, canvas: &mut Canvas, _app: &App) {
        if self.failed {
            widgets::page(canvas);
            let (x, y) = (PAGE.center_x(), PAGE.center_y() + ROW_H / 2);
            canvas.text("card missing or broken", x, y - 8, Font::Normal, Align::Center, RED);
            canvas.text("enter: look again   esc: back", x, y + 10, Font::Small, Align::Center, LIGHT_GREY);
            return;
        }
        widgets::frame(canvas, PAGE);

        // Where we are: the end of the path, if it is too long
        canvas.fill(Area::new(1, PAGE.y + 1, WIDTH - 2, PATH_BAR_H - 1), DARK_GREY);
        let path: Vec<char> = format!("/{}", self.path.join("/")).chars().collect();
        let max = ((WIDTH - 16) / Font::Small.char_width()) as usize;
        let shown: String = match path.len() {
            len if len > max => "..".chars().chain(path[len - (max - 2)..].iter().copied()).collect(),
            _ => path.into_iter().collect(),
        };
        canvas.text(&shown, 8, PAGE.y + PATH_BAR_H / 2 + 1, Font::Small, Align::Left, WHITE);

        self.list.draw(canvas, self.rows(), |canvas, index, row| {
            let y = row.center_y();
            if index == 0 {
                widgets::label(canvas, row, "<");
                canvas.text("d: delete  r: rename", row.right() - 8, y, Font::Small, Align::Right, LIGHT_GREY);
                return;
            }
            let (text, color) = match self.entries.get(index - 1) {
                Some(entry) if !entry.is_file => (entry.label(), canvas.accent),
                Some(entry) if entry.can_open() => (entry.label(), WHITE),
                Some(entry) => (entry.label(), GREY),
                None => (self.note().unwrap_or_default().to_string(), GREY),
            };
            canvas.text(&widgets::fit(&text, 24), row.x + 8, y, Font::Normal, Align::Left, color);
        });
    }

    fn event(&mut self, event: Event, app: &mut App) -> Action<App> {
        let Event::Key(key) = event else { return self.activate(app) };
        match key.nav() {
            Key::Enter => self.activate(app),
            key if key.is_back() => self.up(app),
            _ if self.failed => Action::None,
            Key::Char('d') => self.delete(app),
            Key::Char('r') => self.rename(app),
            key => Action::redraw_if(self.list.key(key, self.rows())),
        }
    }

    /// Something may have been deleted or renamed; `renamed` is its new name.
    fn resumed(&mut self, renamed: Option<String>, app: &mut App) {
        self.load(app);
        if let Some(name) = renamed {
            self.select_name(&name); // the order may have changed
        }
    }
}

/// The folder's entries, folders first, then by name, and whether there are more than fit. Names starting with a dot are left out.
fn read_folder(folder: &Path) -> io::Result<(Vec<Entry>, bool)> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if entries.len() == MAX_ENTRIES {
            entries.sort();
            return Ok((entries, true));
        }
        entries.push(Entry { is_file: !entry.file_type()?.is_dir(), sort_name: name.to_lowercase(), name });
    }
    entries.sort();
    Ok((entries, false))
}

/// The start of a file, as text.
fn preview(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    file.by_ref().take(PREVIEW_MAX).read_to_end(&mut bytes)?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if size > PREVIEW_MAX {
        text.push_str("\n...");
    } else if text.is_empty() {
        text.push_str("(empty)");
    }
    Ok(text)
}

/// Deletes a file, or a folder with everything in it. If something can't be deleted, the rest may already be gone.
fn remove(path: &Path) -> io::Result<()> {
    if !fs::metadata(path)?.is_dir() {
        return fs::remove_file(path);
    }
    // All names first: deleting from a folder while reading it can skip some
    let names = fs::read_dir(path)?.map(|entry| Ok(entry?.file_name())).collect::<io::Result<Vec<_>>>()?;
    for name in names {
        remove(&path.join(name))?;
    }
    fs::remove_dir(path)
}
