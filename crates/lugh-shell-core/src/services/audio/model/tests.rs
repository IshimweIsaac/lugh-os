use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::state::same_volume;
use super::*;

pub(super) const SINKS: &str = include_str!("../fixtures/sinks.json");
pub(super) const SOURCES: &str = include_str!("../fixtures/sources.json");
pub(super) const STREAMS: &str = include_str!("../fixtures/sink-inputs.json");
pub(super) const INFO: &str = include_str!("../fixtures/info.json");

pub(super) const BT_SINK: &str = "bluez_output.AA_BB_CC_DD_EE_FF.1";
pub(super) const BT_SOURCE: &str = "bluez_input.AA_BB_CC_DD_EE_FF";
pub(super) const ALSA_SINK: &str = "alsa_output.pci-0000_00_1f.3.analog-stereo";

pub(super) fn model() -> Model {
    let mut m = Model::default();
    m.apply(ClassData::Sinks(parse_sinks(SINKS).unwrap_or_default()));
    m.apply(ClassData::Sources(
        parse_sources(SOURCES).unwrap_or_default(),
    ));
    m.apply(ClassData::Streams(
        parse_streams(STREAMS).unwrap_or_default(),
    ));
    m.apply(ClassData::Server(parse_info(INFO).unwrap_or_default()));
    m
}

#[test]
fn state_follows_the_default_devices() {
    let s = model().state();
    assert!(same_volume(s.volume, 0.42));
    assert!(!s.muted);
    assert!(same_volume(s.mic_volume, 1.0));
    let active: Vec<_> = s
        .outputs
        .iter()
        .filter(|r| r.active)
        .map(|r| &r.id)
        .collect();
    assert_eq!(active, vec![BT_SINK]);
    assert!(s.inputs.iter().any(|r| r.active && r.id == BT_SOURCE));

    let json = s.to_json();
    assert_eq!(json["outputs"][2]["devId"], BT_SINK);
    assert_eq!(json["outputs"][2]["active"], true);
    assert!(json["streams"][0]["streamId"].is_i64());
    assert_eq!(
        json.as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(
            [
                "inputs",
                "micMuted",
                "micVolume",
                "muted",
                "outputs",
                "streams",
                "volume"
            ]
            .map(String::from)
            .to_vec()
        )
    );
}

#[test]
fn switching_the_default_patches_only_what_changed() {
    let mut m = model();
    let before = m.state();
    m.apply(ClassData::Server(Defaults {
        sink: ALSA_SINK.into(),
        source: BT_SOURCE.into(),
    }));
    let patch = before.diff(&m.state());
    let mut keys: Vec<_> = patch.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["muted", "outputs", "volume"]);
    assert_eq!(patch["volume"], 0.0);
    assert_eq!(patch["muted"], true);
    assert!(before.diff(&before).is_empty());
}

#[test]
fn a_dead_server_reduces_to_empty() {
    let mut m = model();
    m.clear();
    let s = m.state();
    assert_eq!(s, AudioState::default());
    assert_eq!(s.to_json()["outputs"], json!([]));
    assert_eq!(s.to_json()["volume"], 0.0);
}

fn set_sink_volume(view: &mut View, id: &str, volume: f64) {
    let mut sinks = view.model.sinks.clone();
    for d in &mut sinks {
        if d.id == id {
            d.volume = volume;
        }
    }
    view.model.apply(ClassData::Sinks(sinks));
}

#[test]
fn own_volume_change_is_not_echoed_during_a_drag() {
    let t0 = Instant::now();
    let ms = Duration::from_millis;
    let mut view = View {
        model: model(),
        ..View::default()
    };
    assert!(!view.reconcile(t0).is_empty()); // first state

    // The UI drags to 0.437; the server reports the lagging 0.43, 0.44.
    view.ui_set(Held::Volume, t0, |s| s.volume = 0.437);
    set_sink_volume(&mut view, BT_SINK, 0.43);
    assert!(view.reconcile(t0 + ms(60)).is_empty());
    view.ui_set(Held::Volume, t0 + ms(100), |s| s.volume = 0.5);
    set_sink_volume(&mut view, BT_SINK, 0.44);
    assert!(view.reconcile(t0 + ms(300)).is_empty()); // hold restarted at 100
    assert_eq!(view.holds.next_expiry(), Some(t0 + ms(100) + ECHO_HOLD));

    // Hold over, the write landed: nothing to say.
    set_sink_volume(&mut view, BT_SINK, 0.5);
    assert!(view.reconcile(t0 + ms(351)).is_empty());
    assert_eq!(view.holds.next_expiry(), None);

    // Somebody else changes it: patched at once.
    set_sink_volume(&mut view, BT_SINK, 0.3);
    let patch = view.reconcile(t0 + ms(400));
    assert_eq!(Value::Object(patch), json!({ "volume": 0.3 }));
}

#[test]
fn a_write_that_did_not_land_is_corrected_after_the_hold() {
    let t0 = Instant::now();
    let mut view = View {
        model: model(),
        ..View::default()
    };
    view.reconcile(t0);
    view.ui_set(Held::Muted, t0, |s| s.muted = true);
    view.ui_set(Held::Volume, t0, |s| s.volume = 0.9);
    assert!(view.reconcile(t0 + Duration::from_millis(249)).is_empty());
    let patch = view.reconcile(t0 + ECHO_HOLD);
    assert_eq!(
        Value::Object(patch),
        json!({ "volume": 0.42, "muted": false })
    );
}

#[test]
fn stream_holds_cover_one_stream_only() {
    let t0 = Instant::now();
    let mut view = View {
        model: model(),
        ..View::default()
    };
    view.reconcile(t0);
    view.ui_set(Held::StreamVolume(57), t0, |s| s.streams[0].volume = 0.2);
    let mut streams = view.model.streams.clone();
    streams[0].volume = 0.25; // echo of our own write, still moving
    view.model.apply(ClassData::Streams(streams.clone()));
    assert!(view.reconcile(t0 + Duration::from_millis(50)).is_empty());

    streams[1].muted = false; // the other stream changes meanwhile
    view.model.apply(ClassData::Streams(streams));
    let patch = view.reconcile(t0 + Duration::from_millis(80));
    assert_eq!(patch["streams"][0]["volume"], 0.2);
    assert_eq!(patch["streams"][1]["muted"], false);

    // A stream that ended drops out even while held.
    view.model.apply(ClassData::Streams(vec![]));
    let patch = view.reconcile(t0 + Duration::from_millis(90));
    assert_eq!(patch["streams"], json!([]));
}

#[test]
fn subscribe_lines() {
    assert_eq!(
        parse_event("Event 'change' on sink #19478"),
        Dirty::of(&[Class::Sinks])
    );
    assert_eq!(
        parse_event("Event 'new' on sink-input #412"),
        Dirty::of(&[Class::Streams])
    );
    assert_eq!(
        parse_event("Event 'change' on source #7"),
        Dirty::of(&[Class::Sources])
    );
    assert_eq!(
        parse_event("Event 'change' on server #4294967295"),
        Dirty::of(&[Class::Server])
    );
    assert_eq!(
        parse_event("Event 'change' on card #43"),
        Dirty::of(&[Class::Sinks, Class::Sources])
    );
    // Our own pactl runs show up as clients: they must not wake a re-read.
    assert!(parse_event("Event 'new' on client #20125").is_empty());
    assert!(parse_event("Event 'remove' on source-output #3").is_empty());
    assert!(parse_event("Got SIGINT, exiting.").is_empty());

    let mut dirty = Dirty::default();
    dirty.add(parse_event("Event 'change' on sink #1"));
    dirty.add(parse_event("Event 'change' on server #1"));
    assert_eq!(
        dirty.classes().collect::<Vec<_>>(),
        vec![Class::Sinks, Class::Server]
    );
    assert_eq!(Dirty::ALL.classes().count(), 4);
}

#[test]
fn writes_become_pactl_arguments() {
    let args = |w: Write| w.pactl_args().join(" ");
    assert_eq!(
        args(Write::Volume(0.404)),
        "set-sink-volume @DEFAULT_SINK@ 40%"
    );
    assert_eq!(
        args(Write::Volume(3.0)),
        "set-sink-volume @DEFAULT_SINK@ 100%"
    );
    assert_eq!(args(Write::Muted(true)), "set-sink-mute @DEFAULT_SINK@ 1");
    assert_eq!(
        args(Write::MicVolume(0.0)),
        "set-source-volume @DEFAULT_SOURCE@ 0%"
    );
    assert_eq!(
        args(Write::MicMuted(false)),
        "set-source-mute @DEFAULT_SOURCE@ 0"
    );
    assert_eq!(args(Write::Output("a.b".into())), "set-default-sink a.b");
    assert_eq!(args(Write::Input("c".into())), "set-default-source c");
    assert_eq!(
        args(Write::StreamVolume(57, 0.5)),
        "set-sink-input-volume 57 50%"
    );
    assert_eq!(
        args(Write::StreamMuted(57, true)),
        "set-sink-input-mute 57 1"
    );
}

#[test]
fn pending_writes_coalesce_per_slot() {
    let mut p = Pending::default();
    p.push(Write::Volume(0.1));
    p.push(Write::StreamVolume(57, 0.3));
    p.push(Write::Volume(0.2));
    p.push(Write::StreamVolume(63, 0.9));
    p.push(Write::Volume(0.3));
    assert_eq!(
        p.take(),
        vec![
            Write::Volume(0.3),
            Write::StreamVolume(57, 0.3),
            Write::StreamVolume(63, 0.9)
        ]
    );
    assert!(p.take().is_empty());
}
