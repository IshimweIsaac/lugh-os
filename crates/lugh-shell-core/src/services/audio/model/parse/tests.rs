use serde_json::json;

use super::super::percent;
use super::super::state::same_volume;
use super::super::tests::{ALSA_SINK, BT_SINK, BT_SOURCE, SINKS, SOURCES, STREAMS};
use super::*;

#[test]
fn sinks_from_a_real_machine() {
    let sinks = parse_sinks(SINKS).unwrap_or_default();
    let brief: Vec<_> = sinks
        .iter()
        .map(|d| (d.id.as_str(), d.name.as_str(), d.icon, d.volume, d.muted))
        .collect();
    assert_eq!(
        brief,
        vec![
            ("phone_mic", "Phone Mic", "speaker", 1.0, false),
            (ALSA_SINK, "Speakers", "speaker", 0.0, true),
            (BT_SINK, "BT", "headphones", 0.42, false),
        ]
    );
}

#[test]
fn sources_skip_monitors() {
    let sources = parse_sources(SOURCES).unwrap_or_default();
    let brief: Vec<_> = sources
        .iter()
        .map(|d| (d.id.as_str(), d.name.as_str(), d.icon))
        .collect();
    assert_eq!(
        brief,
        vec![
            (
                "alsa_input.pci-0000_00_1f.3.analog-stereo",
                "Built-in microphone",
                "mic"
            ),
            (BT_SOURCE, "BT", "headphones"),
        ]
    );
}

#[test]
fn streams_skip_event_sounds_and_speech_dispatcher() {
    let streams = parse_streams(STREAMS).unwrap_or_default();
    assert_eq!(
        streams,
        vec![
            Stream {
                id: 57,
                name: "Firefox".into(),
                icon: "firefox".into(),
                volume: 0.8,
                muted: false
            },
            Stream {
                id: 63,
                name: "Chromium".into(),
                icon: "chromium".into(),
                volume: 1.0,
                muted: true
            },
        ]
    );
}

#[test]
fn bad_json_is_an_error_not_a_panic() {
    assert!(parse_sinks("Connection failure: Connection refused").is_err());
    assert!(parse_streams("[{\"mute\":true}]").is_err());
    assert_eq!(parse_sinks("[]").unwrap_or_default(), vec![]);
    assert_eq!(parse_info("{}").unwrap_or_default(), Defaults::default());
}

fn raw_device(json: Value) -> RawDevice {
    serde_json::from_value(json).unwrap_or_else(|e| panic!("fixture: {e}"))
}

fn named(json: Value, input: bool) -> (String, &'static str) {
    let d = raw_device(json);
    let dev = device(&d, input);
    (dev.name, dev.icon)
}

#[test]
fn names_and_icons() {
    assert_eq!(
        named(
            json!({
                "name": "alsa_output.pci-0000_00_1f.3.hdmi-stereo",
                "description": "Built-in Audio Digital Stereo (HDMI)",
                "properties": { "device.form_factor": "internal",
                    "device.profile.description": "Digital Stereo (HDMI)" },
                "ports": [{ "name": "hdmi-output-0", "description": "HDMI / DisplayPort", "type": "HDMI" }],
                "active_port": "hdmi-output-0",
            }),
            false
        ),
        ("HDMI / DisplayPort".to_owned(), "monitor")
    );
    assert_eq!(
        named(
            json!({
                "name": "alsa_output.pci-0000_00_1f.3.analog-stereo",
                "description": "Built-in Audio Analog Stereo",
                "properties": { "device.form_factor": "internal" },
                "ports": [{ "name": "analog-output-headphones", "description": "Headphones", "type": "Headphones" }],
                "active_port": "analog-output-headphones",
            }),
            false
        ),
        ("Headphones".to_owned(), "headphones")
    );
    assert_eq!(
        named(
            json!({
                "name": "alsa_output.usb-Logitech_Inc._Z407-00.analog-stereo",
                "description": "Logitech, Inc. Z407 Analog Stereo",
                "properties": { "device.bus": "usb" },
                "ports": [{ "name": "analog-output", "description": "Analog Output", "type": "Analog" }],
                "active_port": "analog-output",
            }),
            false
        ),
        ("Logitech Z407".to_owned(), "speaker")
    );
    assert_eq!(
        named(
            json!({
                "name": "bluez_output.11_22.1", "description": "JBL Flip 6",
                "properties": { "device.form_factor": "speaker" },
            }),
            false
        ),
        ("JBL Flip 6".to_owned(), "speaker")
    );
    assert_eq!(
        named(
            json!({
                "name": "alsa_input.usb-Blue_Yeti-00.analog-stereo",
                "description": "Blue Yeti Analog Stereo",
                "properties": { "device.bus": "usb" },
            }),
            true
        ),
        ("Blue Yeti".to_owned(), "mic")
    );
    // Nothing left after cleaning: fall back to the pactl name.
    assert_eq!(
        named(json!({ "name": "null", "description": "" }), false).0,
        "null"
    );
}

#[test]
fn stream_icon_guesses() {
    let icon = |props: Value| {
        let map: BTreeMap<String, Value> = serde_json::from_value(props).unwrap_or_default();
        stream_icon(&map)
    };
    assert_eq!(
        icon(json!({ "application.icon_name": "vlc", "application.process.binary": "x" })),
        "vlc"
    );
    assert_eq!(
        icon(
            json!({ "application.name": "Google Chrome", "application.process.binary": "chrome" })
        ),
        "google-chrome"
    );
    assert_eq!(
        icon(json!({ "application.name": "Spotify", "application.process.binary": "spotify" })),
        "spotify"
    );
    assert_eq!(
        icon(json!({ "application.id": "org.gnome.Music.desktop" })),
        "org.gnome.Music"
    );
    assert_eq!(
        icon(json!({ "application.name": "My Player" })),
        "my-player"
    );
    assert_eq!(icon(json!({})), "audio-x-generic");
}

#[test]
fn volume_math() {
    let vol = |json: Value| {
        let ch: BTreeMap<String, RawChannel> = serde_json::from_value(json).unwrap_or_default();
        average_volume(&ch)
    };
    assert!(same_volume(
        vol(json!({ "l": { "value": 27525 }, "r": { "value": 27525 } })),
        0.42
    ));
    // Unbalanced channels average; over-amplification shows as full.
    assert!(same_volume(
        vol(json!({ "l": { "value": 65536 }, "r": { "value": 32768 } })),
        0.75
    ));
    assert!(same_volume(
        vol(json!({ "l": { "value": 98304 }, "r": { "value": 98304 } })),
        1.0
    ));
    assert!(same_volume(
        vol(json!({ "mono": { "value_percent": " 37% " } })),
        0.37
    ));
    assert!(same_volume(vol(json!({})), 0.0));
    assert_eq!(percent(0.404), 40);
    assert_eq!(percent(1.7), 100);
    assert_eq!(percent(-1.0), 0);
    assert_eq!(percent(f64::NAN), 0);
}
