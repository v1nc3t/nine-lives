use crate::app::App;
use crate::device::Join;
use crate::ui::{
    Action, Align, Area, Canvas, Color, Event, Font, GREY, Key, LIGHT_GREY, List, RED, TextField, View, WHITE, modal, widgets,
};
use crate::wifi::{Found, Network};

const ROW_H: i32 = 17;
const PASSWORD_MAX: usize = 63;

/// Joins a Wi-Fi network: scans, lists what it found, asks for the password, and closes once joined.
/// Tab turns Wi-Fi off and closes, in every state.
pub struct WifiPopup {
    state: State,
    networks: Vec<Found>, // what the last scan found
    list: List,
    password: TextField,
}

enum State {
    /// Power saving keeps Wi-Fi off: only says so.
    PowerSaving,
    Scanning,
    List,
    Password,
    /// `saved`: with a remembered password.
    Connecting {
        network: Network,
        saved: bool,
    },
    Failed,
}

impl WifiPopup {
    /// Switches Wi-Fi on and starts a scan.
    pub fn new(app: &mut App) -> Self {
        let mut popup = Self {
            state: State::PowerSaving,
            networks: Vec::new(),
            list: List::new(modal::CONTENT, ROW_H),
            password: new_password(),
        };
        if !app.settings.power_saving {
            if app.change(|s| s.wifi = true) {
                app.device.wifi_power(true); // not set_wifi(): that also joins the remembered network, which gets in the way of a scan
            }
            popup.scan(app);
        }
        popup
    }

    fn scan(&mut self, app: &mut App) {
        app.device.wifi_scan();
        self.state = State::Scanning;
    }

    fn selected(&self) -> Option<&Found> {
        self.networks.get(self.list.selected())
    }

    /// Enter in the list.
    fn choose(&mut self, app: &mut App) {
        let Some(found) = self.selected().cloned() else { return self.scan(app) }; // nothing to pick: look again
        self.password = new_password();
        if let Some(known) = app.networks.find(&found.ssid) {
            let network = known.clone();
            self.join(network, true, app);
        } else if found.secured {
            self.state = State::Password;
        } else {
            self.join(Network { ssid: found.ssid, password: String::new() }, false, app);
        }
    }

    /// Enter in the password field.
    fn submit(&mut self, app: &mut App) -> Action<App> {
        match self.selected() {
            Some(found) if !self.password.is_empty() => {
                let network = Network { ssid: found.ssid.clone(), password: self.password.text() };
                self.join(network, false, app);
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    fn join(&mut self, network: Network, saved: bool, app: &mut App) {
        app.device.wifi_join(&network);
        self.state = State::Connecting { network, saved };
    }

    /// Back from connecting: to the password if there is one to type, else to the list.
    fn retry(&mut self) -> Action<App> {
        let secured = self.selected().is_some_and(|found| found.secured);
        self.state = if secured { State::Password } else { State::List };
        Action::Redraw
    }

    fn draw_list(&self, canvas: &mut Canvas, app: &App) {
        if self.networks.is_empty() {
            modal::message(canvas, 55, "no networks found", WHITE);
            modal::hint(canvas, "enter: rescan  esc: close  tab: off");
            return;
        }
        // Beside the title, as the list leaves no room for a hint line
        canvas.text("tab: off", modal::BOX.right() - 8, modal::BOX.y + 11, Font::Small, Align::Right, LIGHT_GREY);
        self.list.draw(canvas, self.networks.len(), |canvas, index, row| {
            let network = &self.networks[index];
            let color = if index == self.list.selected() { canvas.accent } else { WHITE };
            let icon_y = row.center_y() - 4;
            if app.networks.find(&network.ssid).is_some() {
                check_icon(canvas, row.x + 8, icon_y, color);
            } else if network.secured {
                padlock_icon(canvas, row.x + 8, icon_y, color);
            }
            canvas.text(&widgets::fit(&network.ssid, 18), row.x + 20, row.center_y(), Font::Normal, Align::Left, color);
            signal_icon(canvas, row.right() - 8, row.bottom() - 4, network.rssi, color);
        });
    }

    fn draw_password(&self, canvas: &mut Canvas, app: &App) {
        let y = modal::BOX.y + 33;
        canvas.text("password", modal::BOX.x + 8, y, Font::Small, Align::Left, LIGHT_GREY);
        if app.caps {
            canvas.text("CAPS", modal::BOX.right() - 8, y, Font::Small, Align::Right, canvas.accent);
        }
        self.password.draw(canvas);
        modal::detail(canvas, 80, "opt: show  fn+`: esc  tab: off", LIGHT_GREY);
    }
}

impl View<App> for WifiPopup {
    fn draw(&self, canvas: &mut Canvas, app: &App) {
        let ssid = self.selected().map_or("wifi", |found| &found.ssid);
        let mut message = |title, text, color, hint| {
            modal::frame(canvas, title);
            modal::message(canvas, 55, text, color);
            modal::hint(canvas, hint);
        };
        match self.state {
            State::PowerSaving => message("wifi", "power saving is on", WHITE, "esc: close"),
            State::Scanning => message("wifi", "scanning...", WHITE, "esc: cancel   tab: wifi off"),
            State::Connecting { .. } => message(ssid, "connecting...", WHITE, "esc: cancel   tab: wifi off"),
            State::Failed => message(ssid, "couldn't connect", RED, "any key: retry   tab: wifi off"),
            State::List => {
                modal::frame(canvas, "networks");
                self.draw_list(canvas, app);
            }
            State::Password => {
                modal::frame(canvas, ssid);
                self.draw_password(canvas, app);
            }
        }
    }

    fn event(&mut self, event: Event, app: &mut App) -> Action<App> {
        // BtnGO works like Enter, but only where there is something to pick or submit
        let key = match (event, &self.state) {
            (Event::Key(key), _) => key,
            (Event::Button, State::PowerSaving | State::List | State::Password) => Key::Enter,
            (Event::Button, _) => return Action::None,
        };
        if key == Key::Tab && !matches!(self.state, State::PowerSaving) {
            app.set_wifi(false);
            return Action::Close;
        }
        match self.state {
            State::PowerSaving if key == Key::Enter || key.is_back() => Action::Close,
            State::Scanning if key.is_back() => Action::Close,
            State::PowerSaving | State::Scanning => Action::None,
            State::List => match key {
                Key::Enter => {
                    self.choose(app);
                    Action::Redraw
                }
                key if key.is_back() => Action::Close,
                key => Action::redraw_if(self.list.key(key, self.networks.len())),
            },
            State::Password => match key {
                Key::Enter => self.submit(app),
                Key::Esc => {
                    self.state = State::List;
                    Action::Redraw
                }
                Key::CapsLock => Action::Redraw,
                key => Action::redraw_if(self.password.key(key)),
            },
            State::Connecting { .. } if key.is_back() => {
                app.device.wifi_leave();
                self.retry()
            }
            State::Connecting { .. } => Action::None,
            State::Failed => self.retry(),
        }
    }

    fn tick(&mut self, app: &mut App) -> Action<App> {
        match &self.state {
            State::Scanning => match app.device.wifi_found() {
                Some(found) => {
                    self.networks = crate::wifi::tidy(found);
                    self.list.select(0, self.networks.len());
                    self.state = State::List;
                    Action::Redraw
                }
                None => Action::None,
            },
            State::Connecting { network, saved } => match app.device.wifi_join_state() {
                Join::Trying => Action::None,
                Join::Joined => {
                    app.remember_network(network.clone());
                    Action::Close
                }
                Join::Failed => {
                    app.device.wifi_leave();
                    if *saved {
                        app.forget_network(&network.ssid); // its password is probably out of date
                    }
                    self.state = State::Failed;
                    Action::Redraw
                }
            },
            _ => Action::None,
        }
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn closed(&mut self, app: &mut App) {
        app.rejoin_wifi(); // a scan or a cancelled join may have dropped the connection
    }
}

fn new_password() -> TextField {
    let area = Area::new(modal::BOX.x + 8, modal::BOX.y + 42, modal::BOX.w - 16, 24);
    TextField::new(area, PASSWORD_MAX).masked()
}

/// The network has a password.
fn padlock_icon(canvas: &mut Canvas, x: i32, y: i32, color: Color) {
    canvas.outline(Area::new(x + 1, y, 5, 5), color);
    canvas.fill(Area::new(x, y + 3, 7, 5), color);
}

/// The network's password is remembered.
fn check_icon(canvas: &mut Canvas, x: i32, y: i32, color: Color) {
    for y in [y, y + 1] {
        canvas.line(x, y + 4, x + 2, y + 6, color);
        canvas.line(x + 2, y + 6, x + 6, y, color);
    }
}

fn signal_icon(canvas: &mut Canvas, right: i32, bottom: i32, rssi: i8, color: Color) {
    let bars = match rssi {
        -55.. => 4,
        -65.. => 3,
        -75.. => 2,
        _ => 1,
    };
    for i in 0..4 {
        let height = 2 + i * 2;
        let bar = Area::new(right - 15 + i * 4, bottom - height, 3, height);
        canvas.fill(bar, if i < bars { color } else { GREY });
    }
}
