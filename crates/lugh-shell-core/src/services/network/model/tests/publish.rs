use std::time::Instant;

use serde_json::{Value, json};

use super::super::publish::STRENGTH_INTERVAL;
use super::*;

#[test]
fn patches_carry_only_changed_keys() {
    let mut m = machine();
    let mut p = Publisher::default();
    let t0 = Instant::now();
    let (patch, wait) = p.update(m.view(), t0, &[]);
    let patch = patch.unwrap_or_default();
    assert!(wait.is_none());
    assert!(patch.contains_key("networks") && patch.contains_key("ssid"));
    assert!(
        !patch.contains_key("airplaneMode"),
        "default value unchanged"
    );

    assert_eq!(p.update(m.view(), t0, &[]), (None, None));

    cmd(&mut m, Command::Rescan);
    let (patch, _) = p.update(m.view(), t0, &[]);
    assert_eq!(
        Value::Object(patch.unwrap_or_default()),
        json!({ "scanning": true })
    );

    // Forced keys go out even when unchanged.
    let (patch, _) = p.update(m.view(), t0, &["wifiEnabled"]);
    assert_eq!(
        Value::Object(patch.unwrap_or_default()),
        json!({ "wifiEnabled": true })
    );
    assert_eq!(p.published(), &m.view());
}

#[test]
fn strength_noise_is_damped_and_rate_limited() {
    let mut m = machine();
    let mut p = Publisher::default();
    let t0 = Instant::now();
    p.update(m.view(), t0, &[]);
    let later = t0 + Duration::from_secs(10);

    // ±4 is noise: nothing, not even a pending flush.
    m.handle(Input::ApStrength("/ap/1".to_owned(), 74));
    m.handle(Input::ApStrength("/ap/3".to_owned(), 52));
    assert_eq!(p.update(m.view(), later, &[]), (None, None));

    // A real move is published at once when the last patch is old…
    m.handle(Input::ApStrength("/ap/1".to_owned(), 60));
    let (patch, wait) = p.update(m.view(), later, &[]);
    let patch = patch.unwrap_or_default();
    assert!(wait.is_none());
    assert_eq!(patch["strength"], 60);
    assert_eq!(patch["networks"][0]["strength"], 60);
    assert_eq!(patch["networks"][2]["strength"], 55, "noise kept damped");
    assert_eq!(patch.len(), 2);

    // …and held back when one went out less than 2 s ago.
    m.handle(Input::ApStrength("/ap/1".to_owned(), 50));
    let soon = later + Duration::from_millis(500);
    let (patch, wait) = p.update(m.view(), soon, &[]);
    assert!(patch.is_none());
    assert_eq!(wait, Some(Duration::from_millis(1500)));
    let (patch, wait) = p.update(m.view(), later + STRENGTH_INTERVAL, &[]);
    assert_eq!(patch.unwrap_or_default()["strength"], 50);
    assert!(wait.is_none());
}

#[test]
fn real_changes_are_never_held_back() {
    let mut m = machine();
    let mut p = Publisher::default();
    let t0 = Instant::now();
    p.update(m.view(), t0, &[]);
    // Ordering changes from strength wait for the interval…
    m.handle(Input::ApStrength("/ap/3".to_owned(), 95));
    let (patch, wait) = p.update(m.view(), t0 + Duration::from_millis(100), &[]);
    assert!(patch.is_none() && wait.is_some());
    // …but a state change goes out immediately, with everything pending.
    state(&mut m, 30, 100, 0);
    let (patch, wait) = p.update(m.view(), t0 + Duration::from_millis(200), &[]);
    let patch = patch.unwrap_or_default();
    assert!(wait.is_none());
    assert_eq!(patch["connected"], false);
    assert_eq!(patch["ssid"], "");
    assert_eq!(patch["networks"][0]["ssid"], "Cafe");
    assert_eq!(patch["networks"][0]["strength"], 95);
}
