//! The phone link. The device presents itself as a Bluetooth LE accessory (a media remote without keys yet): phones list
//! those in their own Bluetooth settings and reconnect to a paired one by themselves. One phone is remembered at a time.
//! An iPhone also tells its time when it connects.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use esp_idf_svc::sys;
use esp32_nimble::enums::{AuthReq, SecurityIOCap};
use esp32_nimble::utilities::BleUuid;
use esp32_nimble::{BLEAdvertisementData, BLEConnDesc, BLEDevice, BLEHIDDevice, BLEServer};
use nine_lives_core::clock;
use nine_lives_core::device::Phone;
use nine_lives_core::screens::bluetooth::NAME;

use crate::waker::wake;

// How often to advertise, in units of 0.625 ms: quick while a new phone is looking for us, slow while waiting for the remembered one
const FAST: (u16, u16) = (0xA0, 0xF0); // 100 - 150 ms
const SLOW: (u16, u16) = (0x640, 0x7D0); // 1 - 1.25 s

const HID_SERVICE: BleUuid = BleUuid::Uuid16(0x1812);
const CURRENT_TIME: u16 = 0x2A2B;
const KEYBOARD_APPEARANCE: u16 = 0x03C1;
const MIN_FREE_RAM: u32 = 80 * 1024; // what the radio takes; it hangs if it runs out while starting

/// Describes the accessory's report: one 16-bit media key.
const REPORT_MAP: &[u8] = &[
    0x05, 0x0C, // usage page: consumer
    0x09, 0x01, // usage: consumer control
    0xA1, 0x01, // collection (application)
    0x85, 0x01, //   report ID 1
    0x15, 0x00, //   logical min 0
    0x26, 0xFF, 0x03, //   logical max 0x3FF
    0x19, 0x00, //   usage min 0
    0x2A, 0xFF, 0x03, //   usage max 0x3FF
    0x75, 0x10, //   report size 16 bits
    0x95, 0x01, //   report count 1
    0x81, 0x00, //   input (array)
    0xC0, // end collection
];

// Shared with the Bluetooth task, which calls the functions at the bottom of this file
static PAIRING: AtomicBool = AtomicBool::new(false);
static CONNECTED: AtomicBool = AtomicBool::new(false); // and encrypted
static REMEMBERED: Mutex<Option<String>> = Mutex::new(None); // the phone's address
static PHONE_TIME: Mutex<Option<i64>> = Mutex::new(None);

const RETRY_MS: u32 = 300;

#[derive(Default)]
pub struct Bluetooth {
    on: bool,
    retry: bool, // advertising did not start
}

impl Bluetooth {
    pub fn power(&mut self, on: bool, battery: u8) {
        if on == self.on {
            return;
        }
        if on {
            // SAFETY: only reads a counter
            let free = unsafe { sys::esp_get_free_internal_heap_size() };
            if free < MIN_FREE_RAM {
                log::error!("no room for Bluetooth: {free} bytes of RAM left");
                return;
            }
            match start(battery) {
                Ok(()) => self.on = true,
                Err(error) => {
                    log::error!("Bluetooth did not start: {error}");
                    stop();
                }
            }
        } else {
            stop();
            self.on = false;
        }
    }

    pub fn phone(&self) -> Phone {
        match REMEMBERED.lock().unwrap().clone() {
            _ if !self.on => Phone::Off,
            None => Phone::None,
            Some(address) if CONNECTED.load(Ordering::Relaxed) => Phone::Connected(address),
            Some(address) => Phone::Away(address),
        }
    }

    pub fn pairing(&mut self, open: bool) {
        PAIRING.store(open, Ordering::Relaxed);
        self.advertise_again();
    }

    pub fn forget(&mut self) {
        if !self.on {
            return;
        }
        let device = BLEDevice::take();
        for address in device.bonded_addresses().unwrap_or_default() {
            let _ = device.delete_bond(&address); // also disconnects it
        }
        *REMEMBERED.lock().unwrap() = None;
        self.advertise_again();
    }

    pub fn time(&mut self) -> Option<i64> {
        PHONE_TIME.lock().unwrap().take()
    }

    /// Advertises whenever no phone is connected.
    pub fn update(&mut self) {
        self.retry = false;
        if !self.on {
            return;
        }
        let device = BLEDevice::take();
        let mut advertising = device.get_advertising().lock();
        if advertising.is_advertising() || device.get_server().connected_count() > 0 {
            return;
        }
        let new_phone = PAIRING.load(Ordering::Relaxed) && REMEMBERED.lock().unwrap().is_none();
        let (min, max) = if new_phone { FAST } else { SLOW };
        // Fails for a moment right after a connection
        self.retry = advertising.min_interval(min).max_interval(max).start().is_err();
    }

    pub fn next_update(&self) -> Option<u32> {
        (self.on && self.retry).then_some(RETRY_MS)
    }

    /// The pace may have changed: stop, and `update` starts again.
    fn advertise_again(&self) {
        if self.on {
            let _ = BLEDevice::take().get_advertising().lock().stop();
        }
    }
}

fn start(battery: u8) -> Result<(), esp32_nimble::BLEError> {
    BLEDevice::init(); // take() only does this the first time
    let device = BLEDevice::take();
    BLEDevice::set_device_name(NAME)?;
    // Pair and remember (bond), without a passkey: neither side has to type one
    device.security().set_auth(AuthReq::Bond | AuthReq::Sc).set_io_cap(SecurityIOCap::NoInputNoOutput).resolve_rpa();
    *REMEMBERED.lock().unwrap() = device.bonded_addresses()?.first().map(|address| address.to_string());

    let server = device.get_server();
    server.advertise_on_disconnect(false); // `update` does, at the right pace
    server.on_connect(|_, phone| {
        // Asks a new phone to pair, and the remembered one to encrypt with its saved key
        // SAFETY: a plain call into the Bluetooth stack
        unsafe { sys::ble_gap_security_initiate(phone.conn_handle()) };
    });
    server.on_disconnect(|_, _| {
        CONNECTED.store(false, Ordering::Relaxed);
        wake(); // to advertise again
    });
    server.on_authentication_complete(|server, phone, result| authenticated(server, phone, result.is_ok()));

    let mut hid = BLEHIDDevice::new(server);
    hid.pnp(0x02, 0xE502, 0xA111, 0x0210);
    hid.hid_info(0x00, 0x01);
    hid.report_map(REPORT_MAP);
    hid.input_report(1);
    hid.set_battery_level(battery);

    let mut advert = BLEAdvertisementData::new();
    advert.name(NAME).appearance(KEYBOARD_APPEARANCE).add_service_uuid(HID_SERVICE);
    device.get_advertising().lock().scan_response(false).set_data(&mut advert)
}

fn stop() {
    if let Err(error) = BLEDevice::deinit_full() {
        log::warn!("Bluetooth did not stop: {error}");
    }
    CONNECTED.store(false, Ordering::Relaxed);
}

/// Pairing or encrypting is done. Lets in the remembered phone, or a new one if it may pair.
fn authenticated(server: &mut BLEServer, phone: &BLEConnDesc, ok: bool) {
    let address = phone.id_address();
    let mut remembered = REMEMBERED.lock().unwrap();
    let welcome = match &*remembered {
        Some(known) => *known == address.to_string(),
        None => PAIRING.load(Ordering::Relaxed),
    };
    if ok && welcome {
        *remembered = Some(address.to_string());
        CONNECTED.store(true, Ordering::Relaxed);
        wake();
        ask_time(phone.conn_handle());
        return;
    }
    if !welcome {
        let _ = BLEDevice::take().delete_bond(&address); // a stranger that has just paired
    }
    let _ = server.disconnect(phone.conn_handle());
}

/// An iPhone answers this; an Android phone has no such value.
fn ask_time(connection: u16) {
    let uuid = sys::ble_uuid16_t { u: sys::ble_uuid_t { type_: sys::BLE_UUID_TYPE_16 as u8 }, value: CURRENT_TIME };
    // SAFETY: the stack copies the UUID before it returns, and `got_time` needs no argument
    unsafe { sys::ble_gattc_read_by_uuid(connection, 1, 0xFFFF, &uuid.u, Some(got_time), std::ptr::null_mut()) };
}

/// Called with the phone's time, then once more to say that there is nothing else.
extern "C" fn got_time(
    _connection: u16,
    error: *const sys::ble_gatt_error,
    value: *mut sys::ble_gatt_attr,
    _argument: *mut c_void,
) -> i32 {
    let mut bytes = [0u8; 10];
    let mut length = 0;
    // SAFETY: the stack passes pointers that are null or valid during this call, and gets our buffer's real size
    let ok = unsafe {
        error.as_ref().is_some_and(|error| error.status == 0)
            && value.as_ref().is_some_and(|value| {
                sys::ble_hs_mbuf_to_flat(value.om, bytes.as_mut_ptr().cast(), bytes.len() as u16, &mut length) == 0
            })
    };
    if ok && let Some(time) = clock::from_phone(&bytes[..length as usize]) {
        *PHONE_TIME.lock().unwrap() = Some(time);
        wake();
    }
    0
}
