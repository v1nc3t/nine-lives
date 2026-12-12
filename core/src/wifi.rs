//! The Wi-Fi networks in range and the ones that are remembered.

/// A network's name and password (empty for an open one).
#[derive(Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    pub password: String,
}

/// A network found by a scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub ssid: String,
    pub rssi: i8,
    pub secured: bool,
}

/// Cleans up a scan: one entry per name (the strongest), the strongest first, hidden networks left out.
pub fn tidy(mut found: Vec<Found>) -> Vec<Found> {
    const MAX: usize = 16;
    found.sort_by_key(|network| std::cmp::Reverse(network.rssi));
    let mut tidy: Vec<Found> = Vec::new();
    for network in found {
        if tidy.len() < MAX && !network.ssid.is_empty() && !tidy.iter().any(|t| t.ssid == network.ssid) {
            tidy.push(network);
        }
    }
    tidy
}

/// The networks that were joined before, the most recent first.
#[derive(Default)]
pub struct KnownNetworks(Vec<Network>);

impl KnownNetworks {
    pub const MAX: usize = 6;

    pub fn new(mut networks: Vec<Network>) -> Self {
        networks.truncate(Self::MAX);
        Self(networks)
    }

    pub fn all(&self) -> &[Network] {
        &self.0
    }

    pub fn latest(&self) -> Option<&Network> {
        self.0.first()
    }

    pub fn find(&self, ssid: &str) -> Option<&Network> {
        self.0.iter().find(|network| network.ssid == ssid)
    }

    /// Puts the network first; the oldest one makes room. False if it already was, with the same password.
    pub fn remember(&mut self, network: Network) -> bool {
        if self.latest() == Some(&network) {
            return false;
        }
        self.forget(&network.ssid);
        self.0.insert(0, network);
        self.0.truncate(Self::MAX);
        true
    }

    pub fn forget(&mut self, ssid: &str) {
        self.0.retain(|network| network.ssid != ssid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str, password: &str) -> Network {
        Network { ssid: ssid.into(), password: password.into() }
    }

    fn names(known: &KnownNetworks) -> Vec<&str> {
        known.all().iter().map(|n| n.ssid.as_str()).collect()
    }

    #[test]
    fn remembers_the_latest_first() {
        let mut known = KnownNetworks::default();
        for ssid in ["a", "b", "c", "d", "e", "f", "g"] {
            assert!(known.remember(net(ssid, "x")));
        }
        assert_eq!(names(&known), ["g", "f", "e", "d", "c", "b"]);
        assert!(known.remember(net("d", "new")));
        assert_eq!(names(&known), ["d", "g", "f", "e", "c", "b"]);
        assert!(!known.remember(net("d", "new")), "nothing to save");
        known.forget("g");
        assert_eq!(names(&known), ["d", "f", "e", "c", "b"]);
    }

    #[test]
    fn tidies_a_scan() {
        let found = |ssid: &str, rssi| Found { ssid: ssid.into(), rssi, secured: true };
        let list = tidy(vec![found("home", -80), found("", -20), found("cafe", -60), found("home", -50)]);
        assert_eq!(list, [found("home", -50), found("cafe", -60)]);
    }
}
