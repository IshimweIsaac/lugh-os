//! The state the UI sees, its diff, and echo suppression.

use std::time::Instant;

use serde_json::{Map, Value, json};

use super::{ECHO_HOLD, Model, Stream, VOLUME_EPSILON};

/// A row of `outputs` / `inputs`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeviceRow {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) icon: &'static str,
    pub(crate) active: bool,
}

/// The state of `Services.audio`, as the UI holds it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct AudioState {
    pub(crate) volume: f64,
    pub(crate) muted: bool,
    pub(crate) mic_volume: f64,
    pub(crate) mic_muted: bool,
    pub(crate) outputs: Vec<DeviceRow>,
    pub(crate) inputs: Vec<DeviceRow>,
    pub(crate) streams: Vec<Stream>,
}

pub(super) fn same_volume(a: f64, b: f64) -> bool {
    (a - b).abs() < VOLUME_EPSILON
}

fn same_streams(a: &[Stream], b: &[Stream]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.id == y.id
                && x.name == y.name
                && x.icon == y.icon
                && x.muted == y.muted
                && same_volume(x.volume, y.volume)
        })
}

fn rows_json(rows: &[DeviceRow]) -> Value {
    rows.iter()
        .map(|r| json!({ "devId": r.id, "name": r.name, "icon": r.icon, "active": r.active }))
        .collect()
}

fn streams_json(streams: &[Stream]) -> Value {
    streams
        .iter()
        .map(|s| {
            json!({
                "streamId": s.id, "name": s.name, "icon": s.icon,
                "volume": s.volume, "muted": s.muted,
            })
        })
        .collect()
}

impl AudioState {
    /// Full state with the QML property names.
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "volume": self.volume,
            "muted": self.muted,
            "micVolume": self.mic_volume,
            "micMuted": self.mic_muted,
            "outputs": rows_json(&self.outputs),
            "inputs": rows_json(&self.inputs),
            "streams": streams_json(&self.streams),
        })
    }

    /// The keys of `new` that differ from `self` (arrays whole).
    pub(crate) fn diff(&self, new: &Self) -> Map<String, Value> {
        let mut d = Map::new();
        if !same_volume(self.volume, new.volume) {
            d.insert("volume".into(), json!(new.volume));
        }
        if self.muted != new.muted {
            d.insert("muted".into(), json!(new.muted));
        }
        if !same_volume(self.mic_volume, new.mic_volume) {
            d.insert("micVolume".into(), json!(new.mic_volume));
        }
        if self.mic_muted != new.mic_muted {
            d.insert("micMuted".into(), json!(new.mic_muted));
        }
        if self.outputs != new.outputs {
            d.insert("outputs".into(), rows_json(&new.outputs));
        }
        if self.inputs != new.inputs {
            d.insert("inputs".into(), rows_json(&new.inputs));
        }
        if !same_streams(&self.streams, &new.streams) {
            d.insert("streams".into(), streams_json(&new.streams));
        }
        d
    }
}

/// A value the UI set itself and must not get patched back mid-drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Volume,
    Muted,
    MicVolume,
    MicMuted,
    StreamVolume(i64),
    StreamMuted(i64),
}

/// The values currently protected from echoes, each until its deadline.
#[derive(Debug, Clone, Default)]
pub(crate) struct Holds(Vec<(Held, Instant)>);

impl Holds {
    /// Protects `key` for [`ECHO_HOLD`] from `now` (restarts a running hold).
    pub(crate) fn hold(&mut self, key: Held, now: Instant) {
        let until = now + ECHO_HOLD;
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = until,
            None => self.0.push((key, until)),
        }
    }
    /// Drops expired holds.
    pub(crate) fn expire(&mut self, now: Instant) {
        self.0.retain(|(_, until)| *until > now);
    }
    pub(crate) fn is_held(&self, key: Held, now: Instant) -> bool {
        self.0.iter().any(|(k, until)| *k == key && *until > now)
    }
    /// When the next hold ends (the moment to confirm the real value).
    pub(crate) fn next_expiry(&self) -> Option<Instant> {
        self.0.iter().map(|(_, until)| *until).min()
    }
}

/// `actual` with every held value replaced by what the UI already shows.
pub(crate) fn overlay(
    mut actual: AudioState,
    shown: &AudioState,
    holds: &Holds,
    now: Instant,
) -> AudioState {
    if holds.is_held(Held::Volume, now) {
        actual.volume = shown.volume;
    }
    if holds.is_held(Held::Muted, now) {
        actual.muted = shown.muted;
    }
    if holds.is_held(Held::MicVolume, now) {
        actual.mic_volume = shown.mic_volume;
    }
    if holds.is_held(Held::MicMuted, now) {
        actual.mic_muted = shown.mic_muted;
    }
    for s in &mut actual.streams {
        let Some(old) = shown.streams.iter().find(|o| o.id == s.id) else {
            continue;
        };
        if holds.is_held(Held::StreamVolume(s.id), now) {
            s.volume = old.volume;
        }
        if holds.is_held(Held::StreamMuted(s.id), now) {
            s.muted = old.muted;
        }
    }
    actual
}

/// The UI-facing half of the service: the server model, what the UI shows,
/// and the holds between them.
#[derive(Debug, Default)]
pub(crate) struct View {
    pub(crate) model: Model,
    pub(crate) shown: AudioState,
    pub(crate) holds: Holds,
}

impl View {
    /// Brings `shown` up to the model (minus held values) and returns the
    /// patch for the UI; empty when nothing visible changed.
    pub(crate) fn reconcile(&mut self, now: Instant) -> Map<String, Value> {
        self.holds.expire(now);
        let next = overlay(self.model.state(), &self.shown, &self.holds, now);
        let patch = self.shown.diff(&next);
        self.shown = next;
        patch
    }

    /// Records a value the UI set optimistically and protects it.
    pub(crate) fn ui_set(&mut self, key: Held, now: Instant, set: impl FnOnce(&mut AudioState)) {
        set(&mut self.shown);
        self.holds.hold(key, now);
    }
}
