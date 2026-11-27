//! The state machine: inputs in, effects out, a view of the state.

use std::collections::{BTreeMap, HashMap};

use super::networks::{ConnectError, Security, build_networks};
use super::publish::View;
use super::{
    CONNECT_TIMEOUT, Command, DEV_ACTIVATED, DEV_CONFIG, DEV_FAILED, DEV_NEED_AUTH, DEV_PREPARE,
    DEV_SECONDARIES, DeviceFacts, Effect, Input, RawAp, Request, SCAN_TIMEOUT, TYPE_ETHERNET,
    TYPE_WIFI, TimerKind,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Attempt {
    id: u64,
    ssid: String,
    secure: bool,
    /// Profile made by this attempt (deleted again when it fails).
    created: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Airplane {
    wifi_was_on: bool,
    bluetooth_was_on: Vec<String>,
}

/// The state machine. Feed it [`Input`]s, run the [`Effect`]s, show the
/// [`View`].
#[derive(Debug, Default)]
pub(in crate::services::network) struct Machine {
    present: bool,
    wireless_enabled: bool,
    primary_type: String,
    device: Option<DeviceFacts>,
    aps: BTreeMap<String, RawAp>,
    known: HashMap<String, String>,
    scanning: bool,
    scan_id: u64,
    attempt: Option<Attempt>,
    next_attempt: u64,
    /// Attempts that ended (kept only until their late `ProfileCreated`).
    last_success: u64,
    last_error: String,
    airplane: Option<Airplane>,
}

const WIFI_KEYS: &[&str] = &["wifiEnabled", "connected", "ssid", "strength"];
const AIRPLANE_KEYS: &[&str] = &["airplaneMode", "wifiEnabled", "connected", "ssid"];

impl Machine {
    /// Applies one input.
    pub(in crate::services::network) fn handle(&mut self, input: Input) -> Vec<Effect> {
        let mut fx = Vec::new();
        match input {
            Input::Command(c) => self.command(c, &mut fx),
            Input::Gone => {
                self.present = false;
                self.wireless_enabled = false;
                self.primary_type.clear();
                self.device = None;
                self.aps.clear();
                self.known.clear();
                self.scanning = false;
                if self.attempt.is_some() {
                    self.fail(ConnectError::Other, &mut fx);
                }
            }
            Input::Loaded(l) => {
                let l = *l;
                self.present = true;
                self.wireless_enabled = l.wireless_enabled;
                self.primary_type = l.primary_type;
                self.device = l.device;
                self.aps = l.aps.into_iter().collect();
                self.known = l.known;
                self.scanning = false;
            }
            Input::WirelessEnabled(on) => self.wireless_enabled = on,
            Input::PrimaryType(t) => self.primary_type = t,
            Input::DeviceState { new, old, reason } => {
                if let Some(d) = &mut self.device {
                    d.state = new;
                }
                if self.attempt.is_some() {
                    if new == DEV_FAILED {
                        self.fail(ConnectError::from_reason(reason), &mut fx);
                    } else if new == DEV_NEED_AUTH && old == DEV_CONFIG {
                        // The handshake was rejected and NetworkManager now
                        // waits for new secrets: that is a wrong password.
                        self.fail(ConnectError::Auth, &mut fx);
                    }
                }
            }
            Input::ActiveAp(ap) => {
                if let Some(d) = &mut self.device {
                    d.active_ap = ap;
                }
            }
            Input::LastScan(t) => {
                if let Some(d) = &mut self.device
                    && d.last_scan != t
                {
                    d.last_scan = t;
                    self.scanning = false;
                }
            }
            Input::ApUpsert(path, ap) => {
                self.aps.insert(path, ap);
            }
            Input::ApStrength(path, s) => {
                if let Some(ap) = self.aps.get_mut(&path) {
                    ap.strength = s;
                }
            }
            Input::ApPaths(paths) => self.aps.retain(|p, _| paths.contains(p)),
            Input::Known(known) => self.known = known,
            Input::ScanFailed => self.scanning = false,
            Input::ProfileCreated { attempt, path } => match &mut self.attempt {
                Some(a) if a.id == attempt => a.created = Some(path),
                _ if attempt == self.last_success => {}
                // The attempt already failed or was replaced: no leftovers.
                _ => fx.push(Effect::Io(Request::DeleteProfile(path))),
            },
            Input::ActivateFailed { attempt } => {
                if self.attempt.as_ref().is_some_and(|a| a.id == attempt) {
                    self.fail(ConnectError::Other, &mut fx);
                }
            }
            Input::BluetoothWasOn(adapters) => match &mut self.airplane {
                Some(a) => a.bluetooth_was_on = adapters,
                // Airplane mode ended before the answer came: undo.
                None if !adapters.is_empty() => {
                    fx.push(Effect::Io(Request::BluetoothOn(adapters)));
                }
                None => {}
            },
            Input::Timeout(TimerKind::Scan, id) => {
                if id == self.scan_id {
                    self.scanning = false;
                }
            }
            Input::Timeout(TimerKind::Connect, id) => {
                if self.attempt.as_ref().is_some_and(|a| a.id == id) {
                    self.fail(ConnectError::Timeout, &mut fx);
                }
            }
        }
        self.check_connected();
        fx
    }

    fn command(&mut self, c: Command, fx: &mut Vec<Effect>) {
        match c {
            Command::SetWifiEnabled(on) => {
                if on {
                    // Wi-Fi on means airplane mode is over (Bluetooth stays
                    // as it is: the user asked for Wi-Fi only).
                    self.airplane = None;
                }
                self.set_wireless(on, fx);
                fx.push(Effect::Republish(WIFI_KEYS));
            }
            Command::SetAirplaneMode(true) => {
                if self.airplane.is_none() {
                    self.airplane = Some(Airplane {
                        wifi_was_on: self.wireless_enabled,
                        bluetooth_was_on: Vec::new(),
                    });
                    self.set_wireless(false, fx);
                    fx.push(Effect::Io(Request::BluetoothOff));
                }
                fx.push(Effect::Republish(AIRPLANE_KEYS));
            }
            Command::SetAirplaneMode(false) => {
                if let Some(saved) = self.airplane.take() {
                    if saved.wifi_was_on {
                        self.set_wireless(true, fx);
                    }
                    if !saved.bluetooth_was_on.is_empty() {
                        fx.push(Effect::Io(Request::BluetoothOn(saved.bluetooth_was_on)));
                    }
                }
                fx.push(Effect::Republish(AIRPLANE_KEYS));
            }
            Command::Rescan => {
                if let Some(d) = &self.device
                    && self.present
                    && self.wireless_enabled
                {
                    self.scan_id += 1;
                    self.scanning = true;
                    fx.push(Effect::Io(Request::Scan {
                        device: d.path.clone(),
                    }));
                    fx.push(Effect::Timer(TimerKind::Scan, self.scan_id, SCAN_TIMEOUT));
                }
            }
            Command::Connect { ssid, password } => self.connect(ssid, password, fx),
            Command::Disconnect => {
                if self.attempt.is_some() {
                    self.abandon(fx);
                }
                if let Some(d) = &self.device
                    && d.state >= DEV_PREPARE
                {
                    fx.push(Effect::Io(Request::Disconnect {
                        device: d.path.clone(),
                    }));
                }
            }
        }
    }

    fn set_wireless(&mut self, on: bool, fx: &mut Vec<Effect>) {
        if !on && self.attempt.is_some() {
            self.abandon(fx);
        }
        if !on {
            self.scanning = false;
        }
        // Optimistic, like the UI: NetworkManager confirms with a signal, and
        // the backend reports the real value if the request is refused.
        if self.present {
            self.wireless_enabled = on;
        }
        fx.push(Effect::Io(Request::SetWireless(on)));
    }

    fn connect(&mut self, ssid: String, password: String, fx: &mut Vec<Effect>) {
        if self.attempt.is_some() {
            self.abandon(fx);
        }
        self.last_error.clear();
        if ssid.is_empty() || (self.current_ssid() == ssid) {
            return;
        }
        let target = self
            .aps
            .iter()
            .filter(|(_, ap)| ap.ssid == ssid)
            .max_by_key(|(_, ap)| ap.strength)
            .map(|(path, ap)| (path.clone(), Security::of(ap.flags, ap.wpa, ap.rsn)));
        let device = self.device.as_ref().map(|d| d.path.clone());
        let (Some(device), Some((ap, security)), true) =
            (device, target, self.present && self.wireless_enabled)
        else {
            self.last_error = ConnectError::NotFound.message(&ssid, false);
            return;
        };
        let secure = security.is_secure();
        let id = self.next_attempt + 1;
        let request = if let Some(profile) = self.known.get(&ssid) {
            let personal = matches!(security, Security::Psk | Security::Sae);
            Request::Activate {
                attempt: id,
                device,
                profile: profile.clone(),
                ap,
                psk: (personal && !password.is_empty()).then_some(password),
            }
        } else {
            match security {
                Security::Wep | Security::Enterprise => {
                    self.last_error = ConnectError::Unsupported.message(&ssid, secure);
                    return;
                }
                Security::Psk | Security::Sae if password.is_empty() => {
                    self.last_error = ConnectError::Auth.message(&ssid, secure);
                    return;
                }
                _ => Request::AddAndActivate {
                    attempt: id,
                    device,
                    ap,
                    ssid: ssid.clone(),
                    security,
                    psk: if secure { password } else { String::new() },
                },
            }
        };
        self.next_attempt = id;
        self.attempt = Some(Attempt {
            id,
            ssid,
            secure,
            created: None,
        });
        fx.push(Effect::Io(request));
        fx.push(Effect::Timer(TimerKind::Connect, id, CONNECT_TIMEOUT));
    }

    /// Ends the attempt with an error for the user.
    fn fail(&mut self, error: ConnectError, fx: &mut Vec<Effect>) {
        if let Some(a) = &self.attempt {
            self.last_error = error.message(&a.ssid, a.secure);
        }
        self.abandon(fx);
    }

    /// Ends the attempt quietly: stops a half-way activation and removes the
    /// profile it made.
    fn abandon(&mut self, fx: &mut Vec<Effect>) {
        let Some(a) = self.attempt.take() else {
            return;
        };
        if let Some(d) = &self.device
            && (DEV_PREPARE..=DEV_SECONDARIES).contains(&d.state)
        {
            fx.push(Effect::Io(Request::Disconnect {
                device: d.path.clone(),
            }));
        }
        if let Some(path) = a.created {
            fx.push(Effect::Io(Request::DeleteProfile(path)));
        }
    }

    fn check_connected(&mut self) {
        if let Some(a) = &self.attempt
            && self.current_ssid() == a.ssid
        {
            self.last_success = a.id;
            self.attempt = None;
            self.last_error.clear();
        }
    }

    /// SSID of the activated Wi-Fi connection, `""` when there is none.
    fn current_ssid(&self) -> &str {
        if !(self.present && self.wireless_enabled) {
            return "";
        }
        self.device
            .as_ref()
            .filter(|d| d.state == DEV_ACTIVATED)
            .and_then(|d| d.active_ap.as_ref())
            .and_then(|p| self.aps.get(p))
            .map_or("", |ap| ap.ssid.as_str())
    }

    /// The QML state right now (strengths undamped: see [`Publisher`](super::Publisher)).
    pub(in crate::services::network) fn view(&self) -> View {
        let ssid = self.current_ssid();
        let wifi_on = self.present && self.wireless_enabled;
        let strength = self
            .aps
            .values()
            .filter(|ap| !ssid.is_empty() && ap.ssid == ssid)
            .map(|ap| ap.strength.min(100))
            .max()
            .unwrap_or(0);
        let other_link = !self.primary_type.is_empty() && self.primary_type != TYPE_WIFI;
        View {
            wifi_available: self.present && self.device.is_some(),
            wifi_enabled: wifi_on,
            airplane_mode: self.airplane.is_some(),
            wired: self.present && self.primary_type == TYPE_ETHERNET,
            connected: self.present && (!ssid.is_empty() || other_link),
            ssid: ssid.to_owned(),
            strength,
            scanning: self.scanning,
            connecting_ssid: self
                .attempt
                .as_ref()
                .map(|a| a.ssid.clone())
                .unwrap_or_default(),
            last_error: self.last_error.clone(),
            networks: if wifi_on {
                build_networks(self.aps.values(), |s| self.known.contains_key(s), ssid)
            } else {
                Vec::new()
            },
        }
    }
}
