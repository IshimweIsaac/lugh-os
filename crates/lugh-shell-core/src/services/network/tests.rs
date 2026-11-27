use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Map, json};

use super::model::{DeviceFacts, Loaded, RawAp};
use super::*;

/// Records requests; answers like NetworkManager and BlueZ would.
#[derive(Debug, Default)]
struct Fake {
    seen: Mutex<Vec<Request>>,
}

impl Backend for Fake {
    async fn run(&self, req: Request) -> Vec<Input> {
        let answer = match &req {
            Request::AddAndActivate { attempt, .. } => vec![Input::ProfileCreated {
                attempt: *attempt,
                path: "/profile/new".to_owned(),
            }],
            Request::BluetoothOff => {
                vec![Input::BluetoothWasOn(vec!["/org/bluez/hci0".to_owned()])]
            }
            Request::SetWireless(on) => vec![Input::WirelessEnabled(*on)],
            _ => Vec::new(),
        };
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(req);
        }
        answer
    }
}

struct Rig {
    service: NetworkService,
    backend: Arc<Fake>,
    patches: UnboundedReceiver<Map<String, Value>>,
}

impl Rig {
    fn new() -> Self {
        let (ptx, patches) = unbounded_channel();
        let sink = Sink::new(move |e| {
            if let Event::Patch { service, data } = e {
                assert_eq!(service, NAME);
                let _ = ptx.send(data);
            }
        });
        let backend = Arc::new(Fake::default());
        let service = NetworkService::spawn(
            &tokio::runtime::Handle::current(),
            sink,
            Arc::clone(&backend),
        );
        Self {
            service,
            backend,
            patches,
        }
    }

    fn feed(&self, input: Input) {
        assert!(self.service.tx.send(input).is_ok());
    }

    /// Patches until one carries `key`; that patch.
    async fn patch_with(&mut self, key: &str) -> Map<String, Value> {
        loop {
            let next = tokio::time::timeout(Duration::from_secs(5), self.patches.recv()).await;
            match next {
                Ok(Some(p)) if p.contains_key(key) => return p,
                Ok(Some(_)) => {}
                _ => panic!("no patch with `{key}`"),
            }
        }
    }

    fn requests(&self) -> Vec<Request> {
        self.backend
            .seen
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

fn loaded() -> Loaded {
    let ap = |ssid: &str, strength, rsn| RawAp {
        ssid: ssid.to_owned(),
        strength,
        flags: u32::from(rsn != 0),
        wpa: 0,
        rsn,
    };
    Loaded {
        wireless_enabled: true,
        primary_type: "802-11-wireless".to_owned(),
        device: Some(DeviceFacts {
            path: "/dev/wifi".to_owned(),
            state: 100,
            active_ap: Some("/ap/1".to_owned()),
            last_scan: 1,
        }),
        aps: vec![
            ("/ap/1".to_owned(), ap("Home", 70, 0x188)),
            ("/ap/2".to_owned(), ap("Office", 50, 0x188)),
        ],
        known: HashMap::from([("Home".to_owned(), "/profile/home".to_owned())]),
    }
}

#[tokio::test]
async fn starts_empty_then_publishes_what_networkmanager_says() {
    let mut rig = Rig::new();
    assert_eq!(rig.service.name(), "network");
    let empty = rig.service.state();
    assert_eq!(empty["wifiAvailable"], false);
    assert_eq!(empty["connected"], false);
    assert_eq!(empty["networks"], json!([]));

    rig.feed(Input::Loaded(Box::new(loaded())));
    let patch = rig.patch_with("networks").await;
    assert_eq!(patch["ssid"], "Home");
    assert_eq!(patch["wifiAvailable"], true);
    assert_eq!(patch["networks"][0]["connected"], true);
    assert_eq!(rig.service.state()["strength"], 70);

    // NetworkManager goes away: the state says so, nothing breaks.
    rig.feed(Input::Gone);
    let patch = rig.patch_with("wifiAvailable").await;
    assert_eq!(patch["wifiAvailable"], false);
    assert_eq!(patch["connected"], false);
    rig.feed(Input::Loaded(Box::new(loaded())));
    assert_eq!(rig.patch_with("connected").await["connected"], true);
}

#[tokio::test]
async fn failed_connect_reports_and_removes_the_new_profile() {
    let mut rig = Rig::new();
    rig.feed(Input::Loaded(Box::new(loaded())));
    rig.patch_with("networks").await;

    let reply = rig
        .service
        .call("connectTo", &[json!("Office"), json!("wrong")]);
    assert_eq!(reply, Ok(Value::Null));
    let patch = rig.patch_with("connectingSsid").await;
    assert_eq!(patch["connectingSsid"], "Office");

    rig.feed(Input::DeviceState {
        new: 50,
        old: 40,
        reason: 0,
    });
    rig.feed(Input::DeviceState {
        new: 60,
        old: 50,
        reason: 0,
    });
    let patch = rig.patch_with("lastError").await;
    assert_eq!(
        patch["lastError"],
        "Couldn't connect to Office. Wrong password?"
    );
    assert_eq!(patch["connectingSsid"], "");

    // Cleanup reaches the backend in order.
    for _ in 0..200 {
        if rig.requests().len() >= 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let seen = rig.requests();
    assert!(matches!(seen[0], Request::AddAndActivate { .. }));
    assert!(seen.contains(&Request::Disconnect {
        device: "/dev/wifi".to_owned()
    }));
    assert!(seen.contains(&Request::DeleteProfile("/profile/new".to_owned())));
}

#[tokio::test]
async fn airplane_mode_round_trip() {
    let mut rig = Rig::new();
    rig.feed(Input::Loaded(Box::new(loaded())));
    rig.patch_with("networks").await;

    assert!(rig.service.call("setAirplaneMode", &[json!(true)]).is_ok());
    let patch = rig.patch_with("airplaneMode").await;
    assert_eq!(patch["airplaneMode"], true);
    assert_eq!(patch["wifiEnabled"], false);
    assert_eq!(patch["connected"], false);
    for _ in 0..200 {
        if rig.requests().len() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Let the Bluetooth answer reach the machine before leaving.
    tokio::time::sleep(Duration::from_millis(20)).await;

    assert!(rig.service.call("setAirplaneMode", &[json!(false)]).is_ok());
    let patch = rig.patch_with("airplaneMode").await;
    assert_eq!(patch["airplaneMode"], false);
    assert_eq!(patch["wifiEnabled"], true);
    for _ in 0..200 {
        if rig.requests().len() >= 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        rig.requests(),
        [
            Request::SetWireless(false),
            Request::BluetoothOff,
            Request::SetWireless(true),
            Request::BluetoothOn(vec!["/org/bluez/hci0".to_owned()]),
        ]
    );
}

#[tokio::test]
async fn calls_validate_and_never_block() {
    let rig = Rig::new();
    assert!(matches!(
        rig.service.call("nope", &[]),
        Err(CallError::UnknownMethod(_))
    ));
    assert!(matches!(
        rig.service.call("setWifiEnabled", &[json!("yes")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        rig.service.call("connectTo", &[]),
        Err(CallError::BadArgs(_))
    ));
    // Without NetworkManager these are accepted and simply do nothing.
    assert_eq!(rig.service.call("rescan", &[]), Ok(Value::Null));
    assert_eq!(rig.service.call("disconnect", &[]), Ok(Value::Null));
    assert_eq!(
        rig.service.call("connectTo", &[json!("X"), Value::Null]),
        Ok(Value::Null)
    );
}
