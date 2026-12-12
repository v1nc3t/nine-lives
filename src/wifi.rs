//! The Wi-Fi radio: looking for networks, joining one, and joining it again when it is lost. Nothing here waits: the radio
//! wakes the main task when it has news, and [`Wifi::update`] moves things along. While connected, the clock is set from
//! the internet.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use cardputer_idf::millis;
use esp_idf_svc::eventloop::{EspSubscription, EspSystemEventLoop, System};
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::netif::IpEvent;
use esp_idf_svc::sntp::{EspSntp, SntpConf};
use esp_idf_svc::sys::{self, EspError};
use esp_idf_svc::wifi::config::ScanConfig;
use esp_idf_svc::wifi::{AuthMethod, ClientConfiguration, Configuration, EspWifi, WifiEvent};
use nine_lives_core::device::Join;
use nine_lives_core::wifi::{Found, Network};

use crate::waker::wake;

const RETRY_MS: u32 = 300; // the driver refuses to scan or join while it is busy with something else
const REJOIN_MS: u32 = 3000;
const SCAN_TIMEOUT_MS: u32 = 20_000; // a scan takes about 3 s, twice that while connected
const JOIN_TIMEOUT_MS: u32 = 15_000;
// The first drop can be the old network's, or a hiccup. A wrong password drops every time.
const JOIN_MAX_DROPS: u32 = 2;

pub struct Wifi {
    events: EspSystemEventLoop,
    radio: Option<Radio>, // None while switched off
}

struct Radio {
    driver: EspWifi<'static>,
    /// How often the driver lost or failed to join a network since the last look. Counted in the system's event task.
    dropped: Arc<AtomicU32>,
    _subscriptions: [EspSubscription<'static, System>; 2],
    join: Option<Joining>,
    scan: Option<Scan>,
    internet_time: Option<EspSntp<'static>>, // sets the system clock while it exists
}

/// The network to be on.
struct Joining {
    ssid: String,
    started: u32,
    drops: u32,
    again_at: Option<u32>, // when to ask the driver (again)
}

struct Scan {
    started: u32,
    again_at: Option<u32>, // None once the driver has accepted it
}

impl Wifi {
    pub fn new() -> Result<Self, EspError> {
        Ok(Self { events: EspSystemEventLoop::take()?, radio: None })
    }

    pub fn power(&mut self, on: bool) {
        if !on {
            self.radio = None;
        } else if self.radio.is_none() {
            match Radio::start(&self.events) {
                Ok(radio) => self.radio = Some(radio),
                Err(error) => log::error!("Wi-Fi did not start: {error}"),
            }
        }
    }

    /// The network we are on, once it has given us an address.
    pub fn ssid(&self) -> Option<String> {
        let radio = self.radio.as_ref()?;
        let join = radio.join.as_ref()?;
        radio.is_up().then(|| join.ssid.clone())
    }

    /// Stops a join that is under way, but stays on the network if there is one.
    pub fn scan(&mut self) {
        let Some(radio) = &mut self.radio else { return };
        if !radio.is_up() {
            radio.leave();
        }
        radio.scan = Some(Scan { started: millis(), again_at: Some(millis()) });
    }

    /// None while the scan is running. Finds nothing if it can't.
    pub fn found(&mut self) -> Option<Vec<Found>> {
        match &mut self.radio {
            Some(radio) => radio.found(),
            None => Some(Vec::new()),
        }
    }

    pub fn join(&mut self, network: &Network) {
        let Some(radio) = &mut self.radio else { return };
        radio.leave();
        if let Err(error) = radio.join(network) {
            log::warn!("can't join '{}': {error}", network.ssid);
        }
    }

    pub fn join_state(&self) -> Join {
        let Some((radio, join)) = self.radio.as_ref().and_then(|radio| Some((radio, radio.join.as_ref()?))) else {
            return Join::Failed;
        };
        if radio.is_up() {
            Join::Joined
        } else if join.drops >= JOIN_MAX_DROPS || elapsed(join.started) >= JOIN_TIMEOUT_MS {
            Join::Failed
        } else {
            Join::Trying
        }
    }

    pub fn leave(&mut self) {
        if let Some(radio) = &mut self.radio {
            radio.leave();
        }
    }

    pub fn update(&mut self) {
        if let Some(radio) = &mut self.radio {
            radio.update();
        }
    }

    pub fn next_update(&self) -> Option<u32> {
        self.radio.as_ref()?.next_update()
    }
}

impl Radio {
    fn start(events: &EspSystemEventLoop) -> Result<Self, EspError> {
        // SAFETY: only `Wifi` uses the modem through this type, and it has one `Radio` at most. (Bluetooth shares the
        // antenna, which ESP-IDF takes care of.)
        let modem = unsafe { Modem::steal() };
        let mut driver = EspWifi::new(modem, events.clone(), None)?;
        let dropped = Arc::new(AtomicU32::new(0));
        let counter = dropped.clone();
        let wifi_news = events.subscribe::<WifiEvent, _>(move |event| {
            if let WifiEvent::StaDisconnected(_) = event {
                counter.fetch_add(1, Ordering::Relaxed);
            }
            wake();
        })?;
        let address_news = events.subscribe::<IpEvent, _>(|_| wake())?;
        driver.set_configuration(&Configuration::Client(ClientConfiguration::default()))?;
        driver.start()?;
        Ok(Self { driver, dropped, _subscriptions: [wifi_news, address_news], join: None, scan: None, internet_time: None })
    }

    fn is_up(&self) -> bool {
        self.driver.is_up().unwrap_or(false)
    }

    fn join(&mut self, network: &Network) -> Result<(), EspError> {
        let too_long = EspError::from_infallible::<{ sys::ESP_ERR_INVALID_SIZE }>();
        if self.scan.take().is_some() {
            let _ = self.driver.stop_scan(); // fails if it was done already
        }
        self.driver.set_configuration(&Configuration::Client(ClientConfiguration {
            ssid: network.ssid.as_str().try_into().map_err(|_| too_long)?,
            password: network.password.as_str().try_into().map_err(|_| too_long)?,
            // The weakest security to accept
            auth_method: if network.password.is_empty() { AuthMethod::None } else { AuthMethod::WPA },
            ..Default::default()
        }))?;
        self.dropped.store(0, Ordering::Relaxed);
        self.join = Some(Joining { ssid: network.ssid.clone(), started: millis(), drops: 0, again_at: Some(millis()) });
        Ok(())
    }

    fn leave(&mut self) {
        self.join = None;
        self.internet_time = None;
        let _ = self.driver.disconnect(); // fails if there was nothing to leave
    }

    fn found(&mut self) -> Option<Vec<Found>> {
        let Some(scan) = &mut self.scan else { return Some(Vec::new()) };
        if scan.again_at.is_some_and(is_due) {
            let started = self.driver.start_scan(&ScanConfig::default(), false);
            scan.again_at = started.is_err().then(|| millis() + RETRY_MS);
        }
        let done = scan.again_at.is_none() && self.driver.is_scan_done().unwrap_or(false);
        if !done {
            return None;
        }
        self.scan = None;
        Some(scan_result())
    }

    fn update(&mut self) {
        // Timed out, or its popup was closed and nobody took the result
        if self.scan.as_ref().is_some_and(|scan| elapsed(scan.started) >= SCAN_TIMEOUT_MS) {
            self.scan = None;
        }

        let dropped = self.dropped.swap(0, Ordering::Relaxed);
        let up = self.is_up();
        let busy = self.scan.is_some() || self.driver.is_connected().unwrap_or(false); // connected, but no address yet
        let Some(join) = &mut self.join else { return };
        if dropped > 0 && !up {
            join.drops += dropped;
            let wait = if join.drops < JOIN_MAX_DROPS { RETRY_MS } else { REJOIN_MS };
            join.again_at = Some(millis() + wait);
        }
        if up {
            join.again_at = None;
            join.drops = 0;
            if self.internet_time.is_none() {
                self.internet_time = EspSntp::new_with_callback(&SntpConf::default(), |_| wake())
                    .inspect_err(|error| log::warn!("no internet time: {error}"))
                    .ok();
            }
        } else {
            self.internet_time = None;
            if !busy && join.again_at.is_some_and(is_due) {
                join.again_at = self.driver.connect().is_err().then(|| millis() + RETRY_MS);
            }
        }
    }
}

impl Radio {
    /// In how many ms there is something to do without news from the driver: asking it again, or giving up.
    fn next_update(&self) -> Option<u32> {
        let left = |at: u32| (at.wrapping_sub(millis()) as i32).max(0) as u32;
        let scan = self.scan.as_ref().map(|scan| match scan.again_at {
            Some(at) => left(at),
            None => left(scan.started.wrapping_add(SCAN_TIMEOUT_MS)),
        });
        let join = self.join.as_ref().filter(|_| self.scan.is_none()).and_then(|join| {
            let timeout = JOIN_TIMEOUT_MS.checked_sub(elapsed(join.started)).filter(|_| !self.is_up());
            [join.again_at.map(left), timeout].into_iter().flatten().min()
        });
        scan.or(join)
    }
}

/// Read from the driver directly: `get_scan_result()` fails as a whole if one network's name is not UTF-8.
fn scan_result() -> Vec<Found> {
    const MAX: usize = 40;
    let mut records = vec![sys::wifi_ap_record_t::default(); MAX];
    let mut count = MAX as u16;
    // SAFETY: `count` is the size of `records`; the driver sets it to the number it filled in
    if unsafe { sys::esp_wifi_scan_get_ap_records(&mut count, records.as_mut_ptr()) } != sys::ESP_OK {
        return Vec::new();
    }
    records.truncate(count as usize);
    let found = records.iter().filter_map(|record| {
        let name = record.ssid.split(|&byte| byte == 0).next()?;
        Some(Found {
            ssid: String::from_utf8(name.to_vec()).ok()?, // one that is not text can't be shown or joined
            rssi: record.rssi,
            secured: record.authmode != sys::wifi_auth_mode_t_WIFI_AUTH_OPEN,
        })
    });
    found.collect()
}

fn elapsed(since: u32) -> u32 {
    millis().wrapping_sub(since)
}

fn is_due(at: u32) -> bool {
    millis().wrapping_sub(at) as i32 >= 0
}
