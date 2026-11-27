use std::collections::HashMap;
use std::sync::Mutex;

use futures_util::StreamExt;
use serde_json::json;

use super::model::lucide_icon;
use super::*;
use crate::services::Sink;
use crate::services::power::bus::{Prop, Props};

const HCI: &str = "/org/bluez/hci0";
const BUDS: &str = "/org/bluez/hci0/dev_AC_12_2F_00_11_01";
const KEYS: &str = "/org/bluez/hci0/dev_AC_12_2F_00_11_02";

fn props(items: &[(&str, Prop)]) -> Props {
    items
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn device(address: &str, alias: &str, icon: &str, paired: bool, connected: bool) -> Props {
    props(&[
        ("Address", Prop::Str(address.into())),
        ("Alias", Prop::Str(alias.into())),
        ("Icon", Prop::Str(icon.into())),
        ("Paired", Prop::Bool(paired)),
        ("Connected", Prop::Bool(connected)),
    ])
}

fn sample() -> Model {
    let mut m = Model::default();
    m.change(HCI, ADAPTER, &props(&[("Powered", Prop::Bool(true))]));
    m.change(
        KEYS,
        DEVICE,
        &device(
            "AC:12:2F:00:11:02",
            "MX Keys",
            "input-keyboard",
            true,
            false,
        ),
    );
    let mut buds = HashMap::new();
    buds.insert(
        DEVICE.to_owned(),
        device(
            "AC:12:2F:00:11:01",
            "Keza's Buds",
            "audio-headset",
            true,
            true,
        ),
    );
    buds.insert(BATTERY.to_owned(), props(&[("Percentage", Prop::Int(72))]));
    m.add(BUDS, &buds);
    // Seen during a scan, never paired: not listed.
    m.change(
        "/org/bluez/hci0/dev_00_00_00_00_00_09",
        DEVICE,
        &device("00:00:00:00:00:09", "Stranger", "phone", false, false),
    );
    m
}

#[test]
fn maps_icons() {
    for (bluez, lucide) in [
        ("audio-headset", "headphones"),
        ("audio-headphones", "headphones"),
        ("audio-card", "speaker"),
        ("input-keyboard", "keyboard"),
        ("input-mouse", "mouse"),
        ("phone", "smartphone"),
        ("computer", "laptop"),
        ("input-gaming", "gamepad-2"),
        ("input-tablet", "bluetooth"),
        ("", "bluetooth"),
    ] {
        assert_eq!(lucide_icon(bluez), lucide);
    }
}

#[test]
fn view_lists_paired_or_connected_connected_first() {
    let v = sample().view();
    assert_eq!(
        v,
        json!({
            "available": true,
            "enabled": true,
            "devices": [
                { "address": "AC:12:2F:00:11:01", "name": "Keza's Buds", "icon": "headphones",
                  "paired": true, "connected": true, "battery": 72, "busy": false },
                { "address": "AC:12:2F:00:11:02", "name": "MX Keys", "icon": "keyboard",
                  "paired": true, "connected": false, "battery": -1, "busy": false },
            ],
        })
    );
    assert!(v["devices"][0]["battery"].is_i64());
}

#[test]
fn sorts_by_name_within_a_group_and_falls_back_to_the_address() {
    let mut m = Model::default();
    m.change("/d/1", DEVICE, &device("00:01", "zeta", "", true, false));
    m.change("/d/2", DEVICE, &device("00:02", "Alpha", "", true, false));
    m.change("/d/3", DEVICE, &device("00:03", "", "", false, true));
    let v = m.view();
    let names: Vec<&str> = v["devices"]
        .as_array()
        .map(|a| a.iter().filter_map(|d| d["name"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(names, ["00:03", "Alpha", "zeta"]);
    assert_eq!(v["available"], false);
    assert_eq!(v["enabled"], false);
}

#[test]
fn follows_property_changes_and_removals() {
    let mut m = sample();
    m.change(BUDS, DEVICE, &props(&[("Connected", Prop::Bool(false))]));
    m.change(BUDS, BATTERY, &props(&[("Percentage", Prop::Int(70))]));
    m.change(HCI, ADAPTER, &props(&[("Powered", Prop::Bool(false))]));
    // Unrelated interfaces and properties are ignored.
    m.change(
        BUDS,
        "org.bluez.MediaControl1",
        &props(&[("Connected", Prop::Bool(true))]),
    );
    m.change(BUDS, DEVICE, &props(&[("RSSI", Prop::Int(-60))]));
    let v = m.view();
    assert_eq!(v["enabled"], false);
    assert_eq!(v["devices"][0]["connected"], false);
    assert_eq!(v["devices"][0]["battery"], 70);
    assert_eq!(v["devices"][0]["name"], "Keza's Buds");

    m.remove(BUDS, &[BATTERY.to_owned()]);
    assert_eq!(m.view()["devices"][0]["battery"], -1);
    m.busy.insert("AC:12:2F:00:11:01".into());
    m.remove(
        BUDS,
        &[
            DEVICE.to_owned(),
            "org.freedesktop.DBus.Properties".to_owned(),
        ],
    );
    assert!(m.busy.is_empty());
    assert_eq!(m.view()["devices"].as_array().map(Vec::len), Some(1));
    m.remove(HCI, &[ADAPTER.to_owned()]);
    assert_eq!(m.view()["available"], false);
}

/// Records calls; results are scripted per call.
#[derive(Debug, Clone, Default)]
struct FakeIo {
    calls: Arc<Mutex<Vec<String>>>,
    fail: bool,
    hang: bool,
}

impl FakeIo {
    fn finish(&self, call: String) -> BoxFuture<'static, OpResult> {
        if let Ok(mut c) = self.calls.lock() {
            c.push(call);
        }
        let (fail, hang) = (self.fail, self.hang);
        async move {
            if hang {
                std::future::pending::<()>().await;
            }
            if fail { Err("refused".into()) } else { Ok(()) }
        }
        .boxed()
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

impl BtIo for FakeIo {
    fn set_powered(&self, adapter: &str, on: bool) -> BoxFuture<'static, OpResult> {
        self.finish(format!("powered {adapter} {on}"))
    }
    fn set_connected(&self, device: &str, connect: bool) -> BoxFuture<'static, OpResult> {
        self.finish(format!("connected {device} {connect}"))
    }
}

type Patches = Arc<Mutex<Vec<Value>>>;

fn engine(io: FakeIo) -> (Engine<FakeIo>, Patches) {
    let seen: Patches = Arc::default();
    let s2 = Arc::clone(&seen);
    let sink = Sink::new(move |e| {
        if let Ok(mut v) = s2.lock() {
            v.push(e.to_json()["d"].clone());
        }
    });
    let published = Arc::new(Published::new(NAME, sink, Model::default().view()));
    let mut e = Engine::new(io, published);
    e.model = sample();
    e.publish();
    take(&seen);
    (e, seen)
}

fn take(p: &Patches) -> Vec<Value> {
    p.lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

async fn settle_next(e: &mut Engine<FakeIo>) {
    if let Some(done) = e.ops.next().await {
        e.settle(done);
    }
}

#[tokio::test]
async fn toggle_marks_busy_until_the_call_settles() {
    let io = FakeIo::default();
    let (mut e, seen) = engine(io.clone());
    e.toggle_device("AC:12:2F:00:11:02");
    // A second tap while busy and an unknown address do nothing.
    e.toggle_device("AC:12:2F:00:11:02");
    e.toggle_device("FF:FF:FF:FF:FF:FF");
    assert_eq!(io.calls(), [format!("connected {KEYS} true")]);
    let patches = take(&seen);
    assert_eq!(patches.len(), 1);
    assert_eq!(patches[0]["devices"][1]["busy"], true);
    assert!(patches[0].get("enabled").is_none());

    settle_next(&mut e).await;
    assert_eq!(take(&seen)[0]["devices"][1]["busy"], false);
    // BlueZ then reports the new state; a connected device disconnects.
    e.model
        .change(KEYS, DEVICE, &props(&[("Connected", Prop::Bool(true))]));
    e.toggle_device("AC:12:2F:00:11:02");
    assert_eq!(io.calls()[1], format!("connected {KEYS} false"));
}

#[tokio::test]
async fn failure_and_timeout_clear_busy() {
    let (mut e, seen) = engine(FakeIo {
        fail: true,
        ..FakeIo::default()
    });
    e.toggle_device("AC:12:2F:00:11:01");
    settle_next(&mut e).await;
    assert!(e.model.busy.is_empty());
    assert_eq!(take(&seen).len(), 2);

    let (mut e, _seen) = engine(FakeIo {
        hang: true,
        ..FakeIo::default()
    });
    e.timeout = Duration::from_millis(20);
    e.toggle_device("AC:12:2F:00:11:01");
    assert_eq!(e.model.busy.len(), 1);
    settle_next(&mut e).await;
    assert!(e.model.busy.is_empty());
}

#[tokio::test]
async fn set_enabled_goes_to_the_adapter_and_failure_restores_the_ui() {
    let io = FakeIo::default();
    let (mut e, seen) = engine(io.clone());
    e.set_enabled(false);
    settle_next(&mut e).await;
    assert_eq!(io.calls(), [format!("powered {HCI} false")]);
    assert!(take(&seen).is_empty());

    let (mut e, seen) = engine(FakeIo {
        fail: true,
        ..FakeIo::default()
    });
    e.set_enabled(false);
    settle_next(&mut e).await;
    let patches = take(&seen);
    assert_eq!(patches.len(), 1);
    assert_eq!(patches[0]["enabled"], true);
    assert!(patches[0]["devices"].is_array());

    // BlueZ gone: everything resets, pending work is dropped.
    e.toggle_device("AC:12:2F:00:11:01");
    e.reset();
    assert!(e.ops.is_empty());
    assert_eq!(e.published.state(), Model::default().view());
    e.set_enabled(true);
    assert!(e.ops.is_empty());
}

#[test]
fn call_validates_arguments() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let svc = Bluetooth {
        published: Arc::new(Published::new(
            NAME,
            Sink::new(|_| {}),
            Model::default().view(),
        )),
        tx,
    };
    assert_eq!(
        svc.state(),
        json!({ "available": false, "enabled": false, "devices": [] })
    );
    assert!(svc.call("setEnabled", &[json!(true)]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::SetEnabled(true))));
    assert!(svc.call("toggleDevice", &[json!("AA:BB")]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::ToggleDevice(a)) if a == "AA:BB"));
    assert!(matches!(
        svc.call("setEnabled", &[json!("yes")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("scan", &[]),
        Err(CallError::UnknownMethod(_))
    ));
}
