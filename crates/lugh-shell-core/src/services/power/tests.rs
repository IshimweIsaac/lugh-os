use std::sync::Mutex;

use super::bus::{self, Props};
use super::model::*;
use super::*;
use crate::services::Sink;

fn battery(state: i64, pct: f64, tte: i64, ttf: i64) -> Battery {
    Battery {
        present: true,
        kind: TYPE_BATTERY,
        percentage: pct,
        state,
        time_to_empty: tte,
        time_to_full: ttf,
    }
}

#[test]
fn formats_time_like_the_mock() {
    assert_eq!(format_duration(3 * 3600 + 40 * 60), "3 h 40 min");
    assert_eq!(format_duration(25 * 60), "25 min");
    assert_eq!(format_duration(2 * 3600), "2 h");
    assert_eq!(format_duration(3599), "1 h");
    assert_eq!(format_duration(20), "1 min");
    assert_eq!(format_duration(0), "");
    assert_eq!(format_duration(-5), "");
}

#[test]
fn battery_view_maps_states() {
    let v = battery_view(&battery(STATE_DISCHARGING, 63.6, 13200, 0));
    assert_eq!(
        v,
        BatteryView {
            has_battery: true,
            percent: 64,
            charging: false,
            time: "3 h 40 min".into()
        }
    );
    let v = battery_view(&battery(STATE_CHARGING, 80.0, 0, 1500));
    assert!(v.charging);
    assert_eq!(v.time, "25 min");
    let v = battery_view(&battery(STATE_FULLY_CHARGED, 100.0, 0, 0));
    assert!(v.charging);
    assert_eq!(v.time, "");
    assert!(battery_view(&battery(STATE_PENDING_CHARGE, 79.0, 0, 0)).charging);
    // A line-powered desktop: UPower's DisplayDevice is not a battery.
    let mut desktop = battery(0, 0.0, 0, 0);
    desktop.present = false;
    assert_eq!(battery_view(&desktop), BatteryView::default());
    let mut ups = battery(STATE_DISCHARGING, 50.0, 600, 0);
    ups.kind = 3;
    assert!(!battery_view(&ups).has_battery);
}

#[test]
fn reads_upower_properties() {
    let mut p = Props::new();
    p.insert("IsPresent".into(), bus::Prop::Bool(true));
    p.insert("Type".into(), bus::Prop::Int(2));
    p.insert("Percentage".into(), bus::Prop::Float(41.0));
    p.insert("State".into(), bus::Prop::Int(2));
    p.insert("TimeToEmpty".into(), bus::Prop::Int(600));
    assert_eq!(
        Battery::from_props(&p),
        battery(STATE_DISCHARGING, 41.0, 600, 0)
    );
    assert_eq!(Battery::from_props(&Props::new()), Battery::default());
}

#[test]
fn time_text_changes_at_most_once_a_minute() {
    let t0 = Instant::now();
    let mut th = Throttle::default();
    let view = |pct: f64, tte: i64| battery_view(&battery(STATE_DISCHARGING, pct, tte, 0));
    assert_eq!(th.reduce(view(64.0, 13200), t0).time, "3 h 40 min");
    // 10 s later the estimate moved: percent passes, the text waits.
    let v = th.reduce(view(63.0, 13000), t0 + Duration::from_secs(10));
    assert_eq!((v.percent, v.time.as_str()), (63, "3 h 40 min"));
    let v = th.reduce(view(63.0, 12900), t0 + Duration::from_secs(61));
    assert_eq!(v.time, "3 h 35 min");
    // Plugging in is shown at once.
    let plugged = battery_view(&battery(STATE_CHARGING, 63.0, 0, 1800));
    let v = th.reduce(plugged, t0 + Duration::from_secs(62));
    assert_eq!((v.charging, v.time.as_str()), (true, "30 min"));
    // Unknown is shown at once too, and so is the first estimate after.
    let v = th.reduce(view(63.0, 0), t0 + Duration::from_secs(63));
    assert_eq!(v.time, "");
}

#[test]
fn profiles_are_ordered_and_absent_daemon_is_empty() {
    let p = Profiles {
        active: "performance".into(),
        list: vec!["performance".into(), "weird".into(), "power-saver".into()],
    };
    assert_eq!(ordered_profiles(&p.list), ["power-saver", "performance"]);
    assert_eq!(
        profiles_view(Some(&p)),
        json!({ "profile": "performance", "profiles": ["power-saver", "performance"] })
    );
    assert_eq!(
        profiles_view(None),
        json!({ "profile": "balanced", "profiles": [] })
    );
    let mut props = Props::new();
    props.insert("ActiveProfile".into(), bus::Prop::Str("balanced".into()));
    props.insert(
        "Profiles".into(),
        bus::Prop::List(vec!["balanced".into(), "power-saver".into()]),
    );
    let p = Profiles::from_props(&props);
    assert_eq!(p.active, "balanced");
    assert_eq!(ordered_profiles(&p.list), ["power-saver", "balanced"]);
}

#[derive(Debug, Default)]
struct FakeIo {
    battery: Option<Battery>,
    profiles: Option<Profiles>,
    set_fails: bool,
}

impl PowerIo for FakeIo {
    async fn battery(&mut self) -> Option<Battery> {
        self.battery.clone()
    }
    async fn profiles(&mut self) -> Option<Profiles> {
        self.profiles.clone()
    }
    async fn set_profile(&mut self, profile: &str) -> Result<(), String> {
        if self.set_fails {
            return Err("denied".into());
        }
        if let Some(p) = &mut self.profiles {
            p.active = profile.to_owned();
        }
        Ok(())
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
    let published = Arc::new(Published::new(NAME, sink, initial_state()));
    (Engine::new(io, published), seen)
}

fn take(p: &Patches) -> Vec<Value> {
    p.lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

#[tokio::test]
async fn engine_patches_only_changes() {
    let (mut e, seen) = engine(FakeIo {
        battery: Some(battery(STATE_DISCHARGING, 64.2, 13200, 0)),
        profiles: Some(Profiles {
            active: "balanced".into(),
            list: KNOWN_PROFILES.iter().map(|s| (*s).to_owned()).collect(),
        }),
        set_fails: false,
    });
    let t0 = Instant::now();
    e.refresh_battery(t0).await;
    e.refresh_profiles().await;
    assert_eq!(
        take(&seen),
        vec![
            json!({ "hasBattery": true, "batteryPercent": 64, "timeRemaining": "3 h 40 min" }),
            json!({ "profiles": ["power-saver", "balanced", "performance"] }),
        ]
    );
    // 64.2 → 64.4 is not a whole point: nothing is sent.
    e.io.battery = Some(battery(STATE_DISCHARGING, 64.4, 13150, 0));
    e.refresh_battery(t0 + Duration::from_secs(5)).await;
    assert!(take(&seen).is_empty());
    e.io.battery = Some(battery(STATE_DISCHARGING, 62.8, 13000, 0));
    e.refresh_battery(t0 + Duration::from_secs(9)).await;
    assert_eq!(take(&seen), vec![json!({ "batteryPercent": 63 })]);

    e.set_profile("performance").await;
    e.refresh_profiles().await;
    assert_eq!(take(&seen), vec![json!({ "profile": "performance" })]);
    // A refused switch re-sends the real profile to undo the optimistic UI.
    e.io.set_fails = true;
    e.set_profile("power-saver").await;
    assert_eq!(take(&seen), vec![json!({ "profile": "performance" })]);
    // Daemons gone: state, not errors.
    e.io.battery = None;
    e.io.profiles = None;
    e.refresh_battery(t0 + Duration::from_secs(10)).await;
    e.refresh_profiles().await;
    e.published.publish(initial_state());
    assert_eq!(e.published.state(), initial_state());
}

#[test]
fn call_validates_arguments() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let svc = Power {
        published: Arc::new(Published::new(NAME, Sink::new(|_| {}), initial_state())),
        tx,
    };
    assert_eq!(svc.name(), "power");
    assert_eq!(svc.state()["profiles"], json!([]));
    assert!(svc.call("setProfile", &[json!("balanced")]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::SetProfile(p)) if p == "balanced"));
    assert!(matches!(
        svc.call("setProfile", &[json!("turbo")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("setProfile", &[]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("nope", &[]),
        Err(CallError::UnknownMethod(_))
    ));
}
