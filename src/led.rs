//! The RGB LED next to the ESP32 (a WS2812): each bit is a pulse, long for 1 and short for 0.

use std::time::Duration;

use esp_idf_svc::hal::gpio::Gpio21;
use esp_idf_svc::hal::rmt::config::{TransmitConfig, TxChannelConfig};
use esp_idf_svc::hal::rmt::encoder::{BytesEncoder, BytesEncoderConfig};
use esp_idf_svc::hal::rmt::{PinState, Pulse, Symbol, TxChannelDriver};
use esp_idf_svc::hal::units::Hertz;
use esp_idf_svc::sys::EspError;

const CLOCK: Hertz = Hertz(10_000_000); // 100 ns steps

pub struct Led {
    channel: TxChannelDriver<'static>,
}

impl Led {
    /// # Safety
    /// Nothing else may use the LED's pin, so there can be only one `Led`.
    pub unsafe fn new() -> Result<Self, EspError> {
        // SAFETY: the caller's promise
        let pin = unsafe { Gpio21::steal() };
        Ok(Self { channel: TxChannelDriver::new(pin, &TxChannelConfig { resolution: CLOCK, ..Default::default() })? })
    }

    /// Red, green and blue. All 0 is off.
    pub fn set(&mut self, [red, green, blue]: [u8; 3]) {
        if let Err(error) = self.send(&[green, red, blue]) {
            log::warn!("LED: {error}");
        }
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), EspError> {
        let bit = |high, low| {
            let pulse = |state, ns| Pulse::new_with_duration(CLOCK, state, Duration::from_nanos(ns));
            Ok::<_, EspError>(Symbol::new(pulse(PinState::High, high)?, pulse(PinState::Low, low)?))
        };
        let encoder = BytesEncoder::with_config(&BytesEncoderConfig {
            bit0: bit(300, 900)?,
            bit1: bit(800, 500)?,
            msb_first: true,
            ..Default::default()
        })?;
        self.channel.send_and_wait(encoder, bytes, &TransmitConfig::default())
    }
}
