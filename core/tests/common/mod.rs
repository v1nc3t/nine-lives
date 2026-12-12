//! A pretend Cardputer: the tests look at and change its `State` while the app runs on it.

use std::cell::{Ref, RefCell, RefMut};
use std::path::PathBuf;
use std::rc::Rc;

use nine_lives_core::app::App;
use nine_lives_core::device::{Device, Join, Phone};
use nine_lives_core::settings::Settings;
use nine_lives_core::shell::Shell;
use nine_lives_core::ui::{Canvas, Event, Key};
use nine_lives_core::wifi::{Found, Network};

pub struct State {
    pub utc: i64,
    pub card: Option<PathBuf>, // the folder that plays the SD card
    pub mounted: bool,
    pub saved: Option<Settings>,
    pub networks: Vec<Network>,
    pub wifi: bool,
    pub joined: Option<String>,
    pub found: Option<Vec<Found>>,
    pub join: Option<(Network, Join)>,
    pub bluetooth: bool,
    pub pairing: bool,
    pub phone: Phone,
    pub phone_time: Option<i64>,
}

pub struct Fake(Rc<RefCell<State>>);

pub struct Tester {
    pub shell: Shell,
    pub canvas: Canvas,
    state: Rc<RefCell<State>>,
}

#[allow(dead_code)] // not every test uses everything
impl Tester {
    pub fn new(card: Option<PathBuf>) -> Self {
        let state = Rc::new(RefCell::new(State {
            utc: 1_700_000_000, // 22:13 UTC
            card,
            mounted: false,
            saved: None,
            networks: Vec::new(),
            wifi: false,
            joined: None,
            found: None,
            join: None,
            bluetooth: false,
            pairing: false,
            phone: Phone::None,
            phone_time: None,
        }));
        let app = App::new(Box::new(Fake(state.clone())), Settings::default(), Vec::new());
        let mut tester = Self { shell: Shell::new(app), canvas: Canvas::new(), state };
        tester.shell.draw(&mut tester.canvas);
        tester
    }

    pub fn state(&self) -> Ref<'_, State> {
        self.state.borrow()
    }

    pub fn state_mut(&self) -> RefMut<'_, State> {
        self.state.borrow_mut()
    }

    /// What the firmware does after it wakes up. True if it drew something.
    pub fn run(&mut self) -> bool {
        self.shell.tick();
        let mut drawn = false;
        while self.shell.draw(&mut self.canvas) {
            drawn = true;
            self.shell.tick();
        }
        drawn
    }

    pub fn key(&mut self, key: Key) {
        self.shell.event(Event::Key(key));
        self.run();
    }

    pub fn button(&mut self) {
        self.shell.event(Event::Button);
        self.run();
    }

    pub fn keys(&mut self, keys: &[Key]) {
        keys.iter().for_each(|&key| self.key(key));
    }

    pub fn text(&mut self, text: &str) {
        text.chars().for_each(|c| self.key(Key::Char(c)));
    }

    /// From the home screen to a row of the settings page.
    pub fn settings_row(&mut self, row: usize) {
        self.keys(&[Key::Char('0'), Key::Enter]);
        self.keys(&vec![Key::Down; row]);
    }

    pub fn settings(&self) -> Settings {
        self.shell.app.settings
    }
}

impl Device for Fake {
    fn update(&mut self) {}
    fn next_update(&self) -> Option<u32> {
        None
    }
    fn save_settings(&mut self, settings: &Settings) {
        self.0.borrow_mut().saved = Some(*settings);
    }
    fn save_networks(&mut self, networks: &[Network]) {
        self.0.borrow_mut().networks = networks.to_vec();
    }
    fn utc(&self) -> i64 {
        self.0.borrow().utc
    }
    fn set_utc(&mut self, utc: i64) {
        self.0.borrow_mut().utc = utc;
    }
    fn sd_root(&self) -> Option<PathBuf> {
        let state = self.0.borrow();
        state.card.clone().filter(|_| state.mounted)
    }
    fn sd_mount(&mut self) -> bool {
        let mut state = self.0.borrow_mut();
        state.mounted = state.card.is_some();
        state.mounted
    }
    fn sd_unmount(&mut self) {
        self.0.borrow_mut().mounted = false;
    }
    fn sd_size(&self) -> Option<u64> {
        self.sd_root().map(|_| 30_436)
    }
    fn wifi_power(&mut self, on: bool) {
        let mut state = self.0.borrow_mut();
        state.wifi = on;
        state.joined = None;
    }
    fn wifi_ssid(&self) -> Option<String> {
        self.0.borrow().joined.clone()
    }
    fn wifi_scan(&mut self) {}
    fn wifi_found(&mut self) -> Option<Vec<Found>> {
        self.0.borrow_mut().found.take()
    }
    fn wifi_join(&mut self, network: &Network) {
        self.0.borrow_mut().join = Some((network.clone(), Join::Trying));
    }
    fn wifi_join_state(&mut self) -> Join {
        let mut state = self.0.borrow_mut();
        let (network, join) = state.join.clone().expect("asked without joining");
        if join == Join::Joined {
            state.joined = Some(network.ssid);
        }
        join
    }
    fn wifi_leave(&mut self) {
        self.0.borrow_mut().join = None;
    }
    fn bluetooth_power(&mut self, on: bool, _battery: u8) {
        self.0.borrow_mut().bluetooth = on;
    }
    fn phone(&self) -> Phone {
        self.0.borrow().phone.clone()
    }
    fn bluetooth_pairing(&mut self, open: bool) {
        self.0.borrow_mut().pairing = open;
    }
    fn bluetooth_forget(&mut self) {
        self.0.borrow_mut().phone = Phone::None;
    }
    fn phone_time(&mut self) -> Option<i64> {
        self.0.borrow_mut().phone_time.take()
    }
}

/// An empty folder to play the SD card.
pub fn empty_card(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-cards").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
