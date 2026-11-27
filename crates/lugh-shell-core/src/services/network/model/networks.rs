//! Access points as rows of `networks`, and why a connection failed.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{
    AP_FLAG_PRIVACY, REASON_NO_SECRETS, REASON_SSID_NOT_FOUND, REASON_SUPPLICANT_TIMEOUT,
    SEC_KEY_MGMT_8021X, SEC_KEY_MGMT_EAP_SUITE_B, SEC_KEY_MGMT_OWE, SEC_KEY_MGMT_PSK,
    SEC_KEY_MGMT_SAE,
};

/// At most this many rows in `networks`.
pub(super) const MAX_NETWORKS: usize = 40;

/// One access point as NetworkManager reports it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::services::network) struct RawAp {
    /// SSID, lossily decoded; empty for hidden networks.
    pub ssid: String,
    /// 0-100.
    pub strength: u8,
    /// `Flags` (NM80211ApFlags).
    pub flags: u32,
    /// `WpaFlags` (NM80211ApSecurityFlags).
    pub wpa: u32,
    /// `RsnFlags` (NM80211ApSecurityFlags).
    pub rsn: u32,
}

/// How an access point is protected, as far as connecting is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::services::network) enum Security {
    /// No encryption, no password.
    Open,
    /// Opportunistic encryption (enhanced open): no password.
    Owe,
    /// WEP: not supported for new profiles.
    Wep,
    /// WPA/WPA2 personal (also WPA2/WPA3 transition).
    Psk,
    /// WPA3 personal only.
    Sae,
    /// 802.1X: needs a profile made elsewhere.
    Enterprise,
}

impl Security {
    /// Classifies an AP from its `Flags`, `WpaFlags` and `RsnFlags`.
    pub(super) fn of(flags: u32, wpa: u32, rsn: u32) -> Self {
        let sec = wpa | rsn;
        if sec & (SEC_KEY_MGMT_8021X | SEC_KEY_MGMT_EAP_SUITE_B) != 0 {
            Self::Enterprise
        } else if sec & SEC_KEY_MGMT_PSK != 0 {
            Self::Psk
        } else if sec & SEC_KEY_MGMT_SAE != 0 {
            Self::Sae
        } else if sec & SEC_KEY_MGMT_OWE != 0 {
            Self::Owe
        } else if flags & AP_FLAG_PRIVACY != 0 || sec != 0 {
            Self::Wep
        } else {
            Self::Open
        }
    }

    /// The `secure` role: a lock in the UI, a password (or sign-in) to join.
    pub(super) fn is_secure(self) -> bool {
        !matches!(self, Self::Open | Self::Owe)
    }
}

/// One row of `Services.network.networks`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::services::network) struct Network {
    pub ssid: String,
    pub strength: u8,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
}

impl Network {
    pub(super) fn to_json(&self) -> Value {
        json!({
            "ssid": self.ssid,
            "strength": self.strength,
            "secure": self.secure,
            "known": self.known,
            "connected": self.connected,
        })
    }
}

pub(super) fn sort_networks(rows: &mut [Network]) {
    rows.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then(b.strength.cmp(&a.strength))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
}

/// Builds the `networks` rows: hidden SSIDs dropped, one row per SSID (the
/// strongest AP wins), connected first, then by strength, capped.
pub(super) fn build_networks<'a>(
    aps: impl IntoIterator<Item = &'a RawAp>,
    is_known: impl Fn(&str) -> bool,
    connected_ssid: &str,
) -> Vec<Network> {
    let mut best: HashMap<&str, &RawAp> = HashMap::new();
    for ap in aps {
        if ap.ssid.is_empty() {
            continue;
        }
        let slot = best.entry(ap.ssid.as_str()).or_insert(ap);
        if ap.strength > slot.strength {
            *slot = ap;
        }
    }
    let mut rows: Vec<Network> = best
        .into_values()
        .map(|ap| Network {
            ssid: ap.ssid.clone(),
            strength: ap.strength.min(100),
            secure: Security::of(ap.flags, ap.wpa, ap.rsn).is_secure(),
            known: is_known(&ap.ssid),
            connected: !connected_ssid.is_empty() && ap.ssid == connected_ssid,
        })
        .collect();
    sort_networks(&mut rows);
    rows.truncate(MAX_NETWORKS);
    rows
}

/// Why a connection attempt failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConnectError {
    /// Wrong or missing password (need-auth, no-secrets, supplicant errors).
    Auth,
    /// The network is not (or no longer) in range.
    NotFound,
    /// Nothing happened for [`CONNECT_TIMEOUT`](super::CONNECT_TIMEOUT).
    Timeout,
    /// WEP or 802.1X without a saved profile.
    Unsupported,
    /// Anything else.
    Other,
}

impl ConnectError {
    /// Maps the `reason` of a device that went to the failed state.
    pub(super) fn from_reason(reason: u32) -> Self {
        match reason {
            REASON_NO_SECRETS..=REASON_SUPPLICANT_TIMEOUT => Self::Auth,
            REASON_SSID_NOT_FOUND => Self::NotFound,
            _ => Self::Other,
        }
    }

    /// The user-facing `lastError`. For a protected network every failure
    /// short of "not there" reads like the mock: a wrong password is by far
    /// the usual cause, and NetworkManager often reports it as a timeout.
    pub(super) fn message(self, ssid: &str, secure: bool) -> String {
        let tail = match self {
            Self::NotFound => " It's out of range.",
            Self::Unsupported => " It needs a sign-in this device can't do yet.",
            Self::Auth => " Wrong password?",
            Self::Timeout | Self::Other if secure => " Wrong password?",
            Self::Timeout => " The network didn't respond.",
            Self::Other => "",
        };
        format!("Couldn't connect to {ssid}.{tail}")
    }
}
