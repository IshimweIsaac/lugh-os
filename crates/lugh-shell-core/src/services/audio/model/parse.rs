//! `pactl` output: JSON lists, device and stream naming, icons, and
//! `subscribe` lines.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::{Class, Defaults, Device, Dirty, Stream, VOLUME_NORM, round_percent};

#[cfg(test)]
mod tests;

#[derive(Debug, Deserialize)]
struct RawChannel {
    #[serde(default)]
    value: Option<f64>,
    #[serde(default)]
    value_percent: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawPort {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct RawDevice {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    volume: BTreeMap<String, RawChannel>,
    #[serde(default)]
    properties: BTreeMap<String, Value>,
    #[serde(default)]
    ports: Vec<RawPort>,
    #[serde(default)]
    active_port: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawStream {
    index: i64,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    volume: BTreeMap<String, RawChannel>,
    #[serde(default)]
    properties: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
struct RawInfo {
    #[serde(default)]
    default_sink_name: String,
    #[serde(default)]
    default_source_name: String,
}

fn prop<'a>(props: &'a BTreeMap<String, Value>, key: &str) -> &'a str {
    props.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Average channel volume as 0..1, in whole percents (150 % shows as 1).
fn average_volume(channels: &BTreeMap<String, RawChannel>) -> f64 {
    let values: Vec<f64> = channels
        .values()
        .filter_map(|c| {
            c.value.map(|v| v / VOLUME_NORM).or_else(|| {
                let pct = c.value_percent.as_deref()?.trim().trim_end_matches('%');
                pct.trim().parse::<f64>().ok().map(|p| p / 100.0)
            })
        })
        .collect();
    if values.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let avg = values.iter().sum::<f64>() / values.len() as f64;
    round_percent(avg)
}

/// Parses `pactl --format=json list sinks`.
pub(crate) fn parse_sinks(json: &str) -> Result<Vec<Device>, serde_json::Error> {
    let raw: Vec<RawDevice> = serde_json::from_str(json)?;
    Ok(raw.iter().map(|d| device(d, false)).collect())
}

/// Parses `pactl --format=json list sources`, without monitor sources.
pub(crate) fn parse_sources(json: &str) -> Result<Vec<Device>, serde_json::Error> {
    let raw: Vec<RawDevice> = serde_json::from_str(json)?;
    Ok(raw
        .iter()
        .filter(|d| {
            prop(&d.properties, "device.class") != "monitor" && !d.name.ends_with(".monitor")
        })
        .map(|d| device(d, true))
        .collect())
}

/// Parses `pactl --format=json list sink-inputs`, without event sounds and
/// the speech-dispatcher keep-alive stream.
pub(crate) fn parse_streams(json: &str) -> Result<Vec<Stream>, serde_json::Error> {
    let raw: Vec<RawStream> = serde_json::from_str(json)?;
    Ok(raw.iter().filter_map(stream).collect())
}

/// Parses `pactl --format=json info`.
pub(crate) fn parse_info(json: &str) -> Result<Defaults, serde_json::Error> {
    let raw: RawInfo = serde_json::from_str(json)?;
    Ok(Defaults {
        sink: raw.default_sink_name,
        source: raw.default_source_name,
    })
}

fn device(d: &RawDevice, input: bool) -> Device {
    let port = d
        .active_port
        .as_deref()
        .and_then(|name| d.ports.iter().find(|p| p.name == name));
    Device {
        id: d.name.clone(),
        name: device_name(d, port, input),
        icon: device_icon(d, port, input),
        volume: average_volume(&d.volume),
        muted: d.mute,
    }
}

fn is_bluetooth(d: &RawDevice) -> bool {
    d.name.starts_with("bluez_")
        || prop(&d.properties, "device.api").starts_with("bluez")
        || prop(&d.properties, "device.bus") == "bluetooth"
}

fn device_icon(d: &RawDevice, port: Option<&RawPort>, input: bool) -> &'static str {
    let form = prop(&d.properties, "device.form_factor");
    if input {
        return if is_bluetooth(d) { "headphones" } else { "mic" };
    }
    let port_text = port
        .map(|p| format!("{} {}", p.kind, p.name).to_ascii_lowercase())
        .unwrap_or_default();
    let name = d.name.to_ascii_lowercase();
    let profile = prop(&d.properties, "device.profile.name").to_ascii_lowercase();
    if port_text.contains("headphone")
        || port_text.contains("headset")
        || matches!(form, "headset" | "headphone" | "hands-free")
    {
        "headphones"
    } else if matches!(form, "speaker" | "portable") {
        "speaker"
    } else if is_bluetooth(d) {
        "headphones"
    } else if ["hdmi", "displayport"]
        .iter()
        .any(|k| port_text.contains(k) || name.contains(k) || profile.contains(k))
    {
        "monitor"
    } else {
        "speaker"
    }
}

/// Profile words PulseAudio appends to a card name.
const PROFILE_SUFFIXES: [&str; 10] = [
    " Analog Stereo",
    " Analog Mono",
    " Digital Stereo (HDMI)",
    " Digital Stereo (IEC958)",
    " Digital Stereo",
    " Analog Surround 5.1",
    " Analog Surround 7.1",
    " Stereo",
    " Mono",
    " Pro",
];
/// Company boilerplate that says nothing about the device.
const VENDOR_NOISE: [&str; 9] = [
    " Co., Ltd.",
    ", Inc.",
    " Inc.",
    ", Ltd.",
    " Ltd.",
    " Corporation",
    " Corp.",
    "(R)",
    "(TM)",
];

fn clean_description(d: &RawDevice) -> String {
    let mut s = d.description.trim().to_owned();
    if s.is_empty() {
        s = prop(&d.properties, "device.description").trim().to_owned();
    }
    let profile = prop(&d.properties, "device.profile.description");
    if !profile.is_empty() && s.len() > profile.len() && s.ends_with(profile) {
        s.truncate(s.len() - profile.len());
    } else if let Some(suffix) = PROFILE_SUFFIXES
        .iter()
        .find(|x| s.len() > x.len() && s.ends_with(**x))
    {
        s.truncate(s.len() - suffix.len());
    }
    for noise in VENDOR_NOISE {
        s = s.replace(noise, "");
    }
    let s = s.replace('_', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() { d.name.clone() } else { s }
}

fn device_name(d: &RawDevice, port: Option<&RawPort>, input: bool) -> String {
    let base = clean_description(d);
    let internal = prop(&d.properties, "device.form_factor") == "internal"
        || base.eq_ignore_ascii_case("Built-in Audio");
    match port {
        Some(p) if internal && !p.description.trim().is_empty() => {
            let desc = p.description.trim();
            let built_in_mic = input
                && (p.name.contains("internal-mic")
                    || desc.starts_with("Internal")
                    || desc.starts_with("Digital"));
            if built_in_mic {
                "Built-in microphone".to_owned()
            } else {
                desc.to_owned()
            }
        }
        _ => base,
    }
}

fn stream(s: &RawStream) -> Option<Stream> {
    let p = &s.properties;
    if prop(p, "media.role") == "event" {
        return None;
    }
    let binary = prop(p, "application.process.binary");
    let app = prop(p, "application.name");
    if binary == "sd_dummy" || app.starts_with("speech-dispatcher") {
        return None;
    }
    let name = [app, prop(p, "media.name"), binary, prop(p, "node.name")]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .unwrap_or("Application")
        .trim()
        .to_owned();
    Some(Stream {
        id: s.index,
        name,
        icon: stream_icon(p),
        volume: average_volume(&s.volume),
        muted: s.mute,
    })
}

/// Binaries whose icon name is not their lowercase name.
const ICON_ALIASES: [(&str, &str); 9] = [
    ("chrome", "google-chrome"),
    ("chromium-browser", "chromium"),
    ("telegram-desktop", "org.telegram.desktop"),
    ("totem", "org.gnome.Totem"),
    ("rhythmbox", "org.gnome.Rhythmbox"),
    ("code", "vscode"),
    ("pw-play", "audio-x-generic"),
    ("pw-cat", "audio-x-generic"),
    ("paplay", "audio-x-generic"),
];

fn stream_icon(p: &BTreeMap<String, Value>) -> String {
    let explicit = prop(p, "application.icon_name");
    if !explicit.is_empty() {
        return explicit.to_owned();
    }
    // A desktop id is the best guess for a themed icon.
    for key in ["application.id", "pipewire.access.portal.app_id"] {
        let id = prop(p, key);
        if !id.is_empty() {
            return id.trim_end_matches(".desktop").to_owned();
        }
    }
    let app = prop(p, "application.name").to_ascii_lowercase();
    let binary = prop(p, "application.process.binary").to_ascii_lowercase();
    // Chromium reports the binary `chrome`; trust its application name.
    if app == "chromium" {
        return app;
    }
    if let Some((_, icon)) = ICON_ALIASES.iter().find(|(b, _)| *b == binary) {
        return (*icon).to_owned();
    }
    let guess = if binary.is_empty() { app } else { binary };
    let guess: String = guess
        .chars()
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .collect();
    if guess.is_empty() {
        "audio-x-generic".to_owned()
    } else {
        guess
    }
}

/// What a `pactl subscribe` line (`Event 'change' on sink #53`) invalidates.
/// Client events are ignored on purpose: every `pactl` we run is a client.
pub(crate) fn parse_event(line: &str) -> Dirty {
    let Some((_, rest)) = line.split_once(" on ") else {
        return Dirty::default();
    };
    let facility = rest.split('#').next().unwrap_or_default().trim();
    match facility {
        "sink" => Dirty::of(&[Class::Sinks]),
        "source" => Dirty::of(&[Class::Sources]),
        "sink-input" => Dirty::of(&[Class::Streams]),
        "server" => Dirty::of(&[Class::Server]),
        // Profile and port changes move devices around.
        "card" => Dirty::of(&[Class::Sinks, Class::Sources]),
        _ => Dirty::default(),
    }
}
