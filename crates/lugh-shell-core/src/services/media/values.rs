//! MPRIS values (`Metadata`, `PlaybackStatus`, …) read from D-Bus variants.

use std::collections::HashMap;

use zbus::zvariant::{self, OwnedValue};

use super::model::{self, Track, Update};

pub(super) fn text(v: &zvariant::Value<'_>) -> Option<String> {
    match v {
        zvariant::Value::Str(s) => Some(s.to_string()),
        zvariant::Value::ObjectPath(p) => Some(p.to_string()),
        zvariant::Value::Value(inner) => text(inner),
        _ => None,
    }
}

/// `xesam:artist` is a list of strings; some players send one string.
pub(super) fn text_list(v: &zvariant::Value<'_>) -> Vec<String> {
    match v {
        zvariant::Value::Array(a) => a.inner().iter().filter_map(text).collect(),
        zvariant::Value::Value(inner) => text_list(inner),
        other => text(other).into_iter().collect(),
    }
}

/// `mpris:length` and `Position` are `x`, but players send every width.
pub(super) fn integer(v: &zvariant::Value<'_>) -> Option<i64> {
    match v {
        zvariant::Value::I64(n) => Some(*n),
        zvariant::Value::U64(n) => i64::try_from(*n).ok(),
        zvariant::Value::I32(n) => Some(i64::from(*n)),
        zvariant::Value::U32(n) => Some(i64::from(*n)),
        zvariant::Value::I16(n) => Some(i64::from(*n)),
        zvariant::Value::U16(n) => Some(i64::from(*n)),
        zvariant::Value::U8(n) => Some(i64::from(*n)),
        #[allow(clippy::cast_possible_truncation)]
        zvariant::Value::F64(f) if f.is_finite() => Some(*f as i64),
        zvariant::Value::Value(inner) => integer(inner),
        _ => None,
    }
}

pub(super) fn track(metadata: &zvariant::Value<'_>) -> Option<Track> {
    let dict = match metadata {
        zvariant::Value::Dict(d) => d,
        zvariant::Value::Value(inner) => return track(inner),
        _ => return None,
    };
    let mut t = Track::default();
    for (key, value) in dict.iter() {
        let zvariant::Value::Str(key) = key else {
            continue;
        };
        match key.as_str() {
            "mpris:trackid" => t.id = text(value).unwrap_or_default(),
            "xesam:title" => t.title = text(value).unwrap_or_default(),
            "xesam:artist" => t.artist = text_list(value).join(", "),
            "mpris:artUrl" => t.art_url = model::art_url(&text(value).unwrap_or_default()),
            "mpris:length" => t.length_us = integer(value).unwrap_or_default(),
            _ => {}
        }
    }
    Some(t)
}

pub(super) fn status_playing(status: &zvariant::Value<'_>) -> Option<bool> {
    text(status).map(|s| s == "Playing")
}

/// The part of a `org.mpris.MediaPlayer2.Player` property map we use.
pub(super) fn player_update(props: &HashMap<String, OwnedValue>) -> Update {
    Update {
        identity: None,
        playing: props.get("PlaybackStatus").and_then(|v| status_playing(v)),
        track: props.get("Metadata").and_then(|v| track(v)),
        position_us: props.get("Position").and_then(|v| integer(v)),
    }
}
