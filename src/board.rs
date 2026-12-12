//! The Cardputer's hardware behind the [`Device`] trait that the screens use.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use esp_idf_svc::sys;
use nine_lives_core::device::{Device, Join, Phone};
use nine_lives_core::settings::Settings;
use nine_lives_core::wifi::{Found, Network};

use crate::bluetooth::Bluetooth;
use crate::flash::Flash;
use crate::sd::{self, Sd};
use crate::wifi::Wifi;

pub struct Board {
    flash: Flash,
    sd: Option<Sd>,
    wifi: Wifi,
    bluetooth: Bluetooth,
}

impl Board {
    /// # Safety
    /// Only once: the board takes the radios and the SD card for itself.
    pub unsafe fn new() -> Result<Self, sys::EspError> {
        let mut board = Self { flash: Flash::new()?, sd: None, wifi: Wifi::new()?, bluetooth: Bluetooth::default() };
        // The clock runs on through deep sleep, but starts at 1970 after a reset
        let built: i64 = env!("BUILD_UTC").parse().unwrap_or(0);
        if board.utc() < built {
            board.set_utc(built);
        }
        Ok(board)
    }

    pub fn saved_settings(&self) -> Settings {
        self.flash.load_settings()
    }

    pub fn saved_networks(&self) -> Vec<Network> {
        self.flash.load_networks()
    }
}

impl Device for Board {
    fn update(&mut self) {
        self.wifi.update();
        self.bluetooth.update();
    }

    fn next_update(&self) -> Option<u32> {
        [self.wifi.next_update(), self.bluetooth.next_update()].into_iter().flatten().min()
    }

    fn save_settings(&mut self, settings: &Settings) {
        if let Err(error) = self.flash.save_settings(settings) {
            log::error!("settings not saved: {error}");
        }
    }

    fn save_networks(&mut self, networks: &[Network]) {
        if let Err(error) = self.flash.save_networks(networks) {
            log::error!("networks not saved: {error}");
        }
    }

    fn utc(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
    }

    fn set_utc(&mut self, utc: i64) {
        let time = sys::timeval { tv_sec: utc, tv_usec: 0 };
        // SAFETY: `time` outlives the call, and no time zone (null) is allowed
        unsafe { sys::settimeofday(&time, std::ptr::null()) };
    }

    fn sd_root(&self) -> Option<PathBuf> {
        self.sd.as_ref().map(|_| sd::ROOT.into())
    }

    fn sd_mount(&mut self) -> bool {
        if self.sd.is_none() {
            // SAFETY: there is one board (see `new`), and it has no other `Sd` right now
            self.sd = unsafe { Sd::mount() }.inspect_err(|error| log::info!("no SD card: {error}")).ok();
        }
        self.sd.is_some()
    }

    fn sd_unmount(&mut self) {
        self.sd = None;
    }

    fn sd_size(&self) -> Option<u64> {
        self.sd.as_ref().map(|sd| sd.size_mb)
    }

    fn wifi_power(&mut self, on: bool) {
        self.wifi.power(on);
    }

    fn wifi_ssid(&self) -> Option<String> {
        self.wifi.ssid()
    }

    fn wifi_scan(&mut self) {
        self.wifi.scan();
    }

    fn wifi_found(&mut self) -> Option<Vec<Found>> {
        self.wifi.found()
    }

    fn wifi_join(&mut self, network: &Network) {
        self.wifi.join(network);
    }

    fn wifi_join_state(&mut self) -> Join {
        self.wifi.join_state()
    }

    fn wifi_leave(&mut self) {
        self.wifi.leave();
    }

    fn bluetooth_power(&mut self, on: bool, battery: u8) {
        self.bluetooth.power(on, battery);
    }

    fn phone(&self) -> Phone {
        self.bluetooth.phone()
    }

    fn bluetooth_pairing(&mut self, open: bool) {
        self.bluetooth.pairing(open);
    }

    fn bluetooth_forget(&mut self) {
        self.bluetooth.forget();
    }

    fn phone_time(&mut self) -> Option<i64> {
        self.bluetooth.time()
    }
}
