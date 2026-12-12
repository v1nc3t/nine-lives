//! What all screens share: the settings, the hardware, and the things that touch both.

use crate::clock;
use crate::config;
use crate::device::{Device, Phone};
use crate::settings::Settings;
use crate::wifi::{KnownNetworks, Network};

/// What the status bar shows. Looked up whenever something happened, so drawing does not have to ask the hardware.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub clock: String,
    pub battery: u8,
    /// The name of the joined Wi-Fi network.
    pub ssid: Option<String>,
    pub phone: Phone,
}

pub struct App {
    pub settings: Settings,
    pub device: Box<dyn Device>,
    pub networks: KnownNetworks,
    pub status: Status,
    /// Battery level in percent, kept up to date by the main loop.
    pub battery: u8,
    /// Whether caps lock is on, kept up to date by the main loop.
    pub caps: bool,
}

impl App {
    /// `settings` and `networks` are the ones kept in flash. The settings file on the SD card, if there is one, replaces the settings.
    pub fn new(device: Box<dyn Device>, settings: Settings, networks: Vec<Network>) -> Self {
        let mut app = Self {
            settings,
            device,
            networks: KnownNetworks::new(networks),
            status: Status::default(),
            battery: 100,
            caps: false,
        };
        app.device.sd_mount();
        app.load_config();
        app.refresh();
        app
    }

    fn load_config(&mut self) {
        let Some(root) = self.device.sd_root() else { return };
        let mut settings = self.settings;
        match config::load(&root, &mut settings) {
            Ok(true) if settings != self.settings => {
                self.settings = settings;
                self.device.save_settings(&settings);
            }
            Ok(true) => {}
            Ok(false) => self.save_config(),
            Err(_) => self.device.sd_unmount(),
        }
    }

    fn save_config(&mut self) {
        if let Some(root) = self.device.sd_root()
            && config::save(&root, &self.settings).is_err()
        {
            self.device.sd_unmount();
        }
    }

    /// Changes the settings and saves them. False if nothing changed.
    ///
    /// `app.change(|s| s.step_volume(1))`
    pub fn change(&mut self, edit: impl FnOnce(&mut Settings)) -> bool {
        let before = self.settings;
        edit(&mut self.settings);
        if self.settings == before {
            return false;
        }
        self.device.save_settings(&self.settings);
        self.save_config();
        true
    }

    /// Looks up the status again. True if it changed.
    pub fn refresh(&mut self) -> bool {
        let status = Status {
            clock: self.clock_text(),
            battery: self.battery,
            ssid: if self.wifi_enabled() { self.device.wifi_ssid() } else { None },
            phone: if self.bluetooth_enabled() { self.device.phone() } else { Phone::Off },
        };
        let changed = status != self.status;
        self.status = status;
        changed
    }

    // Clock

    pub fn clock_text(&self) -> String {
        clock::text(self.device.utc(), self.settings.timezone_minutes())
    }

    pub fn clock_minutes(&self) -> i32 {
        clock::minutes_of_day(self.device.utc(), self.settings.timezone_minutes())
    }

    /// In how many ms the clock shows another minute, at most a second too late.
    pub fn next_minute(&self) -> u32 {
        (60 - self.device.utc().rem_euclid(60)) as u32 * 1000
    }

    pub fn set_clock(&mut self, hours: u8, minutes: u8) {
        let utc = clock::with_time_of_day(self.device.utc(), self.settings.timezone_minutes(), hours, minutes);
        self.device.set_utc(utc);
    }

    /// Sets the clock if the phone has just told its time. It tells its local time, so the time zone in settings must be right.
    pub fn sync_phone_time(&mut self) {
        if let Some(local) = self.device.phone_time() {
            self.device.set_utc(local - self.settings.timezone_minutes() as i64 * 60);
        }
    }

    // Radios. Power saving keeps both off, without changing their own settings.

    pub fn wifi_enabled(&self) -> bool {
        self.settings.wifi && !self.settings.power_saving
    }

    pub fn bluetooth_enabled(&self) -> bool {
        self.settings.bluetooth && !self.settings.power_saving
    }

    /// Switches the radios to what the settings say: at boot and after power saving changed.
    pub fn apply_radios(&mut self) {
        self.device.wifi_power(self.wifi_enabled());
        self.rejoin_wifi();
        self.device.bluetooth_power(self.bluetooth_enabled(), self.battery);
    }

    /// Nothing happens while power saving is on.
    pub fn set_wifi(&mut self, on: bool) {
        if !self.settings.power_saving && self.change(|s| s.wifi = on) {
            self.device.wifi_power(on);
            self.rejoin_wifi();
        }
    }

    /// Nothing happens while power saving is on.
    pub fn set_bluetooth(&mut self, on: bool) {
        if !self.settings.power_saving && self.change(|s| s.bluetooth = on) {
            self.device.bluetooth_power(on, self.battery);
        }
    }

    pub fn toggle_power_saving(&mut self) {
        self.change(|s| s.power_saving = !s.power_saving);
        self.apply_radios();
    }

    /// Joins the latest remembered network, if Wi-Fi is on and not connected.
    pub fn rejoin_wifi(&mut self) {
        if self.wifi_enabled()
            && self.device.wifi_ssid().is_none()
            && let Some(network) = self.networks.latest()
        {
            self.device.wifi_join(network);
        }
    }

    pub fn remember_network(&mut self, network: Network) {
        if self.networks.remember(network) {
            self.device.save_networks(self.networks.all());
        }
    }

    pub fn forget_network(&mut self, ssid: &str) {
        self.networks.forget(ssid);
        self.device.save_networks(self.networks.all());
    }
}
