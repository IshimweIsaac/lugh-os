use serde_json::json;

use super::networks::{ConnectError, MAX_NETWORKS, build_networks};
use super::*;

mod connect;
mod publish;

const PSK: u32 = SEC_KEY_MGMT_PSK | 0x8;
const DEV: &str = "/dev/1";

fn ap(ssid: &str, strength: u8, rsn: u32) -> RawAp {
    RawAp {
        ssid: ssid.to_owned(),
        strength,
        flags: u32::from(rsn != 0),
        wpa: 0,
        rsn,
    }
}

/// Wi-Fi on, connected to "Home" (known), "Cafe" open, "Office" secured.
fn loaded() -> Loaded {
    Loaded {
        wireless_enabled: true,
        primary_type: TYPE_WIFI.to_owned(),
        device: Some(DeviceFacts {
            path: DEV.to_owned(),
            state: DEV_ACTIVATED,
            active_ap: Some("/ap/1".to_owned()),
            last_scan: 100,
        }),
        aps: vec![
            ("/ap/1".to_owned(), ap("Home", 70, PSK)),
            ("/ap/2".to_owned(), ap("Home", 40, PSK)),
            ("/ap/3".to_owned(), ap("Cafe", 55, 0)),
            ("/ap/4".to_owned(), ap("Office", 80, PSK)),
            ("/ap/5".to_owned(), ap("", 90, PSK)),
        ],
        known: HashMap::from([("Home".to_owned(), "/profile/1".to_owned())]),
    }
}

fn machine() -> Machine {
    let mut m = Machine::default();
    assert!(m.handle(Input::Loaded(Box::new(loaded()))).is_empty());
    m
}

fn cmd(m: &mut Machine, c: Command) -> Vec<Effect> {
    m.handle(Input::Command(c))
}

fn connect(m: &mut Machine, ssid: &str, password: &str) -> Vec<Effect> {
    cmd(
        m,
        Command::Connect {
            ssid: ssid.to_owned(),
            password: password.to_owned(),
        },
    )
}

fn io(fx: &[Effect]) -> Vec<&Request> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Io(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn state(m: &mut Machine, new: u32, old: u32, reason: u32) -> Vec<Effect> {
    m.handle(Input::DeviceState { new, old, reason })
}

#[test]
fn security_from_flags() {
    assert_eq!(Security::of(0, 0, 0), Security::Open);
    assert_eq!(Security::of(1, 0, 0), Security::Wep);
    assert_eq!(Security::of(1, 0, PSK), Security::Psk);
    assert_eq!(Security::of(1, PSK, 0), Security::Psk);
    assert_eq!(Security::of(1, 0, SEC_KEY_MGMT_SAE), Security::Sae);
    // WPA2/WPA3 transition joins with a PSK.
    assert_eq!(
        Security::of(1, 0, SEC_KEY_MGMT_SAE | SEC_KEY_MGMT_PSK),
        Security::Psk
    );
    assert_eq!(Security::of(1, 0, SEC_KEY_MGMT_8021X), Security::Enterprise);
    assert_eq!(Security::of(0, 0, SEC_KEY_MGMT_OWE), Security::Owe);
    assert!(!Security::Open.is_secure() && !Security::Owe.is_secure());
    assert!(Security::Psk.is_secure() && Security::Enterprise.is_secure());
}

#[test]
fn networks_dedupe_sort_and_cap() {
    let l = loaded();
    let rows = build_networks(l.aps.iter().map(|(_, a)| a), |s| s == "Home", "Home");
    let names: Vec<&str> = rows.iter().map(|n| n.ssid.as_str()).collect();
    assert_eq!(names, ["Home", "Office", "Cafe"]);
    assert_eq!(rows[0].strength, 70);
    assert!(rows[0].connected && rows[0].known && rows[0].secure);
    assert!(!rows[1].connected && !rows[1].known && rows[1].secure);
    assert!(!rows[2].secure);

    let many: Vec<RawAp> = (0..60u8).map(|i| ap(&format!("n{i}"), i, 0)).collect();
    let rows = build_networks(&many, |_| false, "");
    assert_eq!(rows.len(), MAX_NETWORKS);
    assert_eq!(rows[0].ssid, "n59");
    assert!(rows.iter().all(|n| !n.connected));
}

#[test]
fn view_matches_the_qml_contract() {
    let v = machine().view().to_json();
    assert_eq!(
        v,
        json!({
            "wifiAvailable": true, "wifiEnabled": true, "airplaneMode": false,
            "wired": false, "connected": true, "ssid": "Home", "strength": 70,
            "scanning": false, "connectingSsid": "", "lastError": "",
            "networks": [
                { "ssid": "Home", "strength": 70, "secure": true, "known": true, "connected": true },
                { "ssid": "Office", "strength": 80, "secure": true, "known": false, "connected": false },
                { "ssid": "Cafe", "strength": 55, "secure": false, "known": false, "connected": false },
            ],
        })
    );
    assert!(v["strength"].is_u64() && v["networks"][0]["strength"].is_u64());
}

#[test]
fn absent_and_wired_states() {
    let mut m = Machine::default();
    let v = m.view();
    assert!(!v.wifi_available && !v.connected && v.networks.is_empty());

    m.handle(Input::Loaded(Box::new(Loaded {
        primary_type: TYPE_ETHERNET.to_owned(),
        ..Loaded::default()
    })));
    let v = m.view();
    assert!(v.wired && v.connected && !v.wifi_available && v.ssid.is_empty());

    let mut m = machine();
    m.handle(Input::Gone);
    let v = m.view();
    assert!(!v.wifi_available && !v.wifi_enabled && !v.connected);
    assert!(v.networks.is_empty() && v.ssid.is_empty());
    // …and it comes back by itself.
    m.handle(Input::Loaded(Box::new(loaded())));
    assert!(m.view().connected);
}

#[test]
fn error_messages() {
    assert_eq!(
        ConnectError::Auth.message("Office", true),
        "Couldn't connect to Office. Wrong password?"
    );
    assert_eq!(
        ConnectError::Timeout.message("Office", true),
        "Couldn't connect to Office. Wrong password?"
    );
    assert_eq!(
        ConnectError::Timeout.message("Cafe", false),
        "Couldn't connect to Cafe. The network didn't respond."
    );
    assert_eq!(
        ConnectError::NotFound.message("Cafe", false),
        "Couldn't connect to Cafe. It's out of range."
    );
    assert_eq!(
        ConnectError::Other.message("Cafe", false),
        "Couldn't connect to Cafe."
    );
    assert_eq!(ConnectError::from_reason(7), ConnectError::Auth);
    assert_eq!(ConnectError::from_reason(8), ConnectError::Auth);
    assert_eq!(ConnectError::from_reason(11), ConnectError::Auth);
    assert_eq!(ConnectError::from_reason(53), ConnectError::NotFound);
    assert_eq!(ConnectError::from_reason(1), ConnectError::Other);
}

#[test]
fn rescan_until_last_scan_changes_or_timeout() {
    let mut m = machine();
    let fx = cmd(&mut m, Command::Rescan);
    assert_eq!(
        fx,
        [
            Effect::Io(Request::Scan {
                device: DEV.to_owned()
            }),
            Effect::Timer(TimerKind::Scan, 1, SCAN_TIMEOUT),
        ]
    );
    assert!(m.view().scanning);
    m.handle(Input::LastScan(100));
    assert!(m.view().scanning, "same LastScan is not a new scan");
    m.handle(Input::LastScan(250));
    assert!(!m.view().scanning);

    cmd(&mut m, Command::Rescan);
    m.handle(Input::Timeout(TimerKind::Scan, 1));
    assert!(m.view().scanning, "an old timer does not end a new scan");
    m.handle(Input::Timeout(TimerKind::Scan, 2));
    assert!(!m.view().scanning);

    cmd(&mut m, Command::Rescan);
    m.handle(Input::ScanFailed);
    assert!(!m.view().scanning);

    m.handle(Input::WirelessEnabled(false));
    assert!(cmd(&mut m, Command::Rescan).is_empty());
    assert!(!m.view().scanning);
}

#[test]
fn wifi_toggle_is_optimistic_and_corrects_the_ui() {
    let mut m = machine();
    let fx = cmd(&mut m, Command::SetWifiEnabled(false));
    assert_eq!(io(&fx), [&Request::SetWireless(false)]);
    assert!(fx.iter().any(|e| matches!(e, Effect::Republish(_))));
    let v = m.view();
    assert!(!v.wifi_enabled && !v.connected && v.ssid.is_empty());
    assert!(v.networks.is_empty());
    // Refused: the backend reports the real value.
    m.handle(Input::WirelessEnabled(true));
    assert!(m.view().wifi_enabled && m.view().connected);
}

#[test]
fn airplane_mode_saves_and_restores() {
    let mut m = machine();
    let fx = cmd(&mut m, Command::SetAirplaneMode(true));
    assert_eq!(
        io(&fx),
        [&Request::SetWireless(false), &Request::BluetoothOff]
    );
    assert!(m.view().airplane_mode && !m.view().wifi_enabled);
    m.handle(Input::BluetoothWasOn(vec!["/org/bluez/hci0".to_owned()]));
    // Twice is once.
    assert!(io(&cmd(&mut m, Command::SetAirplaneMode(true))).is_empty());

    let fx = cmd(&mut m, Command::SetAirplaneMode(false));
    assert_eq!(
        io(&fx),
        [
            &Request::SetWireless(true),
            &Request::BluetoothOn(vec!["/org/bluez/hci0".to_owned()]),
        ]
    );
    assert!(!m.view().airplane_mode && m.view().wifi_enabled);
    assert!(io(&cmd(&mut m, Command::SetAirplaneMode(false))).is_empty());
}

#[test]
fn airplane_mode_keeps_what_was_already_off() {
    let mut m = machine();
    m.handle(Input::WirelessEnabled(false));
    cmd(&mut m, Command::SetAirplaneMode(true));
    m.handle(Input::BluetoothWasOn(Vec::new()));
    let fx = cmd(&mut m, Command::SetAirplaneMode(false));
    assert!(io(&fx).is_empty(), "Wi-Fi and Bluetooth were off before");
    assert!(!m.view().wifi_enabled);
}

#[test]
fn airplane_mode_edge_cases() {
    // Left before Bluetooth answered: adapters are powered again.
    let mut m = machine();
    cmd(&mut m, Command::SetAirplaneMode(true));
    cmd(&mut m, Command::SetAirplaneMode(false));
    let fx = m.handle(Input::BluetoothWasOn(vec!["/a".to_owned()]));
    assert_eq!(io(&fx), [&Request::BluetoothOn(vec!["/a".to_owned()])]);

    // Turning Wi-Fi on ends airplane mode.
    let mut m = machine();
    cmd(&mut m, Command::SetAirplaneMode(true));
    let fx = cmd(&mut m, Command::SetWifiEnabled(true));
    assert_eq!(io(&fx), [&Request::SetWireless(true)]);
    assert!(!m.view().airplane_mode);
}

#[test]
fn disconnect_only_when_there_is_something_to_drop() {
    let mut m = machine();
    let fx = cmd(&mut m, Command::Disconnect);
    assert_eq!(
        io(&fx),
        [&Request::Disconnect {
            device: DEV.to_owned()
        }]
    );
    state(&mut m, 30, 100, 0);
    assert!(!m.view().connected);
    assert!(cmd(&mut m, Command::Disconnect).is_empty());
}

#[test]
fn ap_list_follows_the_device() {
    let mut m = machine();
    m.handle(Input::ApUpsert("/ap/8".to_owned(), ap("New", 99, 0)));
    assert_eq!(m.view().networks[1].ssid, "New");
    m.handle(Input::ApPaths(vec!["/ap/1".to_owned(), "/ap/8".to_owned()]));
    let v = m.view();
    let names: Vec<&str> = v.networks.iter().map(|n| n.ssid.as_str()).collect();
    assert_eq!(names, ["Home", "New"]);
    m.handle(Input::ApStrength("/ap/1".to_owned(), 33));
    assert_eq!(m.view().strength, 33);
}
