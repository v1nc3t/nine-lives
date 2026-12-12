//! What the app needs from the hardware. The firmware implements it for the Cardputer (src/board.rs), the tests with a fake.

use std::path::PathBuf;

use crate::settings::Settings;
use crate::wifi::{Found, Network};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Trying,
    Joined,
    /// Wrong password, out of range or timed out.
    Failed,
}

/// The phone link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Phone {
    /// The radio is off, or could not start.
    #[default]
    Off,
    /// No phone is remembered.
    None,
    /// A phone is remembered, but not connected. Its address.
    Away(String),
    Connected(String),
}

pub trait Device {
    /// Moves along work that takes a while: joining a network, waiting for a phone. Called whenever something happened,
    /// and when [`next_update`](Self::next_update) has passed.
    fn update(&mut self);
    /// In how many ms `update` has something to do even if nothing happens. None: not before something does.
    fn next_update(&self) -> Option<u32>;

    // Flash

    fn save_settings(&mut self, settings: &Settings);
    fn save_networks(&mut self, networks: &[Network]);

    // Clock, in seconds since 1970, UTC

    fn utc(&self) -> i64;
    fn set_utc(&mut self, utc: i64);

    // SD card

    /// The folder the card is mounted on, if it is.
    fn sd_root(&self) -> Option<PathBuf>;
    /// Mounts the card if it is not yet: it may have been put in later. True if it is ready.
    fn sd_mount(&mut self) -> bool;
    /// After reading or writing failed: the card was pulled or is broken.
    fn sd_unmount(&mut self);
    /// The card's size in MB.
    fn sd_size(&self) -> Option<u64>;

    // Wi-Fi

    fn wifi_power(&mut self, on: bool);
    /// The joined network.
    fn wifi_ssid(&self) -> Option<String>;
    /// Starts looking for networks; stops a join that is under way.
    fn wifi_scan(&mut self);
    /// The networks found, or None while still looking.
    fn wifi_found(&mut self) -> Option<Vec<Found>>;
    /// Joins a network, and joins it again whenever it is lost.
    fn wifi_join(&mut self, network: &Network);
    fn wifi_join_state(&mut self) -> Join;
    /// Leaves the network, or stops joining it.
    fn wifi_leave(&mut self);

    // Bluetooth

    fn bluetooth_power(&mut self, on: bool, battery: u8);
    fn phone(&self) -> Phone;
    /// While pairing is open a new phone may pair, if none is remembered.
    fn bluetooth_pairing(&mut self, open: bool);
    /// Forgets the phone and drops its connection.
    fn bluetooth_forget(&mut self);
    /// The phone's local time, once each time it told it.
    fn phone_time(&mut self) -> Option<i64>;
}
