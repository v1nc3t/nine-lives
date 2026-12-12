//! The settings and Wi-Fi networks in the chip's flash, under the same names as the Arduino version used, so they carry over.

use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};
use esp_idf_svc::sys::EspError;
use nine_lives_core::settings::Settings;
use nine_lives_core::wifi::{KnownNetworks, Network};

pub struct Flash {
    settings: EspNvs<NvsDefault>,
    networks: EspNvs<NvsDefault>,
}

impl Flash {
    pub fn new() -> Result<Self, EspError> {
        let partition = EspDefaultNvsPartition::take()?;
        Ok(Self {
            settings: EspNvs::new(partition.clone(), "nine-lives", true)?,
            networks: EspNvs::new(partition, "wifi-nets", true)?,
        })
    }

    /// What was never saved keeps its default.
    pub fn load_settings(&self) -> Settings {
        let mut settings = Settings::default();
        for (name, _) in Settings::default().entries() {
            if let Ok(Some(value)) = self.settings.get_u8(name) {
                settings.set(name, value.into());
            }
        }
        settings.fix();
        settings
    }

    /// Flash wears out from writing, but a value that did not change is not written again.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), EspError> {
        settings.entries().into_iter().try_for_each(|(name, value)| self.settings.set_u8(name, value))
    }

    pub fn load_networks(&self) -> Vec<Network> {
        let get = |name: String| self.networks.get_str(&name, &mut [0; 65]).ok().flatten().map(str::to_string);
        (0..KnownNetworks::MAX)
            .map_while(|i| Some(Network { ssid: get(format!("s{i}"))?, password: get(format!("p{i}")).unwrap_or_default() }))
            .collect()
    }

    pub fn save_networks(&self, networks: &[Network]) -> Result<(), EspError> {
        for i in 0..KnownNetworks::MAX {
            let (ssid, password) = (format!("s{i}"), format!("p{i}"));
            if let Some(network) = networks.get(i) {
                self.networks.set_str(&ssid, &network.ssid)?;
                self.networks.set_str(&password, &network.password)?;
            } else {
                self.networks.remove(&ssid)?;
                self.networks.remove(&password)?;
            }
        }
        Ok(())
    }
}
