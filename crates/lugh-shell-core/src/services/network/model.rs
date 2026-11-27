//! Pure core of `Services.network`: no I/O, no clock, no D-Bus types.
//!
//! - [`Machine`] reduces [`Input`]s (facts from NetworkManager, UI commands,
//!   timer expiries, results of requests) into [`Effect`]s (requests to the
//!   backend, timers) and a [`View`](publish::View) (the QML state).
//! - [`Publisher`] turns successive views into patches: only changed keys,
//!   with signal-strength noise damped and rate-limited.

use std::collections::HashMap;
use std::time::Duration;

mod machine;
mod networks;
mod publish;
#[cfg(test)]
mod tests;

pub(super) use machine::Machine;
pub(super) use networks::{RawAp, Security};
pub(super) use publish::Publisher;

/// `scanning` falls back to false after this long without a new `LastScan`.
const SCAN_TIMEOUT: Duration = Duration::from_secs(10);
/// A connection attempt is abandoned after this long.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

// NM80211ApFlags / NM80211ApSecurityFlags.
const AP_FLAG_PRIVACY: u32 = 0x1;
const SEC_KEY_MGMT_PSK: u32 = 0x100;
const SEC_KEY_MGMT_8021X: u32 = 0x200;
const SEC_KEY_MGMT_SAE: u32 = 0x400;
const SEC_KEY_MGMT_OWE: u32 = 0x800;
const SEC_KEY_MGMT_EAP_SUITE_B: u32 = 0x2000;

// NMDeviceState.
const DEV_PREPARE: u32 = 40;
const DEV_CONFIG: u32 = 50;
const DEV_NEED_AUTH: u32 = 60;
const DEV_SECONDARIES: u32 = 90;
const DEV_ACTIVATED: u32 = 100;
const DEV_FAILED: u32 = 120;

// NMDeviceStateReason.
const REASON_NO_SECRETS: u32 = 7;
const REASON_SUPPLICANT_TIMEOUT: u32 = 11;
const REASON_SSID_NOT_FOUND: u32 = 53;

const TYPE_ETHERNET: &str = "802-3-ethernet";
const TYPE_WIFI: &str = "802-11-wireless";

/// The Wi-Fi device as loaded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct DeviceFacts {
    /// Object path of the device.
    pub path: String,
    /// NMDeviceState.
    pub state: u32,
    /// Object path of the active AP, if any.
    pub active_ap: Option<String>,
    /// `LastScan` (CLOCK_BOOTTIME ms, -1 never).
    pub last_scan: i64,
}

/// Everything read from NetworkManager in one go.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Loaded {
    pub wireless_enabled: bool,
    /// `PrimaryConnectionType`, `""` when there is none.
    pub primary_type: String,
    /// The first Wi-Fi device, if the machine has one.
    pub device: Option<DeviceFacts>,
    /// Access points of that device: (object path, AP).
    pub aps: Vec<(String, RawAp)>,
    /// Saved Wi-Fi profiles: SSID → profile object path.
    pub known: HashMap<String, String>,
}

/// A call from the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Command {
    SetWifiEnabled(bool),
    SetAirplaneMode(bool),
    Rescan,
    Connect { ssid: String, password: String },
    Disconnect,
}

/// Which one-shot timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimerKind {
    Scan,
    Connect,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Input {
    Command(Command),
    /// NetworkManager left the bus (or was never there).
    Gone,
    /// NetworkManager (re)appeared: the full set of facts.
    Loaded(Box<Loaded>),
    WirelessEnabled(bool),
    PrimaryType(String),
    /// Device state transition.
    DeviceState {
        new: u32,
        old: u32,
        reason: u32,
    },
    ActiveAp(Option<String>),
    LastScan(i64),
    /// An AP appeared or changed.
    ApUpsert(String, RawAp),
    ApStrength(String, u8),
    /// The device's current AP object paths; others are forgotten.
    ApPaths(Vec<String>),
    /// Saved Wi-Fi profiles: SSID → profile object path.
    Known(HashMap<String, String>),
    /// `RequestScan` was refused.
    ScanFailed,
    /// `AddAndActivateConnection` made this profile for attempt `attempt`.
    ProfileCreated {
        attempt: u64,
        path: String,
    },
    /// The activation request itself was refused.
    ActivateFailed {
        attempt: u64,
    },
    /// Bluetooth adapters that were powered before airplane mode cut them.
    BluetoothWasOn(Vec<String>),
    Timeout(TimerKind, u64),
}

/// A request to the system (executed by the backend).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Request {
    SetWireless(bool),
    Scan {
        device: String,
    },
    /// Activate a saved profile; `psk` replaces its password first.
    Activate {
        attempt: u64,
        device: String,
        profile: String,
        ap: String,
        psk: Option<String>,
    },
    AddAndActivate {
        attempt: u64,
        device: String,
        ap: String,
        ssid: String,
        security: Security,
        psk: String,
    },
    DeleteProfile(String),
    Disconnect {
        device: String,
    },
    /// Power off every Bluetooth adapter; answers `BluetoothWasOn`.
    BluetoothOff,
    /// Power these adapters back on.
    BluetoothOn(Vec<String>),
}

/// What the driver must do after an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Effect {
    Io(Request),
    /// Deliver `Input::Timeout(kind, id)` after the duration.
    Timer(TimerKind, u64, Duration),
    /// Send these state keys even if unchanged: the UI set them
    /// optimistically and may be wrong.
    Republish(&'static [&'static str]),
}
