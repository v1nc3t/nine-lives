//! The SD card. While it is mounted, the files on it work with `std::fs` under [`ROOT`].

use esp_idf_svc::fs::fatfs::Fatfs;
use esp_idf_svc::hal::gpio::{AnyIOPin, Gpio12, Gpio14, Gpio39, Gpio40};
use esp_idf_svc::hal::sd::spi::SdSpiHostDriver;
use esp_idf_svc::hal::sd::{SdCardConfiguration, SdCardDriver};
use esp_idf_svc::hal::spi::config::DriverConfig;
use esp_idf_svc::hal::spi::{Dma, SPI2, SpiDriver};
use esp_idf_svc::io::vfs::MountedFatfs;
use esp_idf_svc::sys::EspError;

pub const ROOT: &str = "/sdcard";
const MAX_OPEN_FILES: usize = 4;

type Card = SdCardDriver<SdSpiHostDriver<'static, SpiDriver<'static>>>;

/// A mounted card. Dropping it unmounts the card and frees its pins.
pub struct Sd {
    _mounted: MountedFatfs<Fatfs<Card>>,
    pub size_mb: u64,
}

impl Sd {
    /// Fails without a card, or with one that is not FAT.
    ///
    /// # Safety
    /// Nothing else may use SPI2 and the card's pins, so there can be only one `Sd` at a time.
    pub unsafe fn mount() -> Result<Self, EspError> {
        // SAFETY: the caller's promise
        let (spi, clock, data_in, data_out, select) =
            unsafe { (SPI2::steal(), Gpio40::steal(), Gpio14::steal(), Gpio39::steal(), Gpio12::steal()) };
        let spi = SpiDriver::new(spi, clock, data_in, Some(data_out), &DriverConfig::default().dma(Dma::Auto(4096)))?;
        let host = SdSpiHostDriver::new(spi, Some(select), AnyIOPin::none(), AnyIOPin::none(), AnyIOPin::none(), None)?;
        let card = SdCardDriver::new_spi(host, &SdCardConfiguration::new())?;
        let csd = card.card().csd;
        let size_mb = csd.capacity as u64 * csd.sector_size as u64 / (1024 * 1024);
        let mounted = MountedFatfs::mount(Fatfs::new_sdcard(0, card)?, ROOT, MAX_OPEN_FILES)?;
        Ok(Self { _mounted: mounted, size_mb })
    }
}
