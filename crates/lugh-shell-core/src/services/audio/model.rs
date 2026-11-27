//! Pure core of `Services.audio`: `pactl` JSON parsing, name and icon mapping,
//! volume math, the state the UI sees, its diff, and echo suppression. No I/O
//! and no clock of its own (callers pass `Instant`s), so all of it is unit
//! tested against output captured from a real PipeWire machine.

use std::time::Duration;

/// PulseAudio's 100 % (`PA_VOLUME_NORM`).
const VOLUME_NORM: f64 = 65536.0;
/// Two volumes closer than this are the same step for the UI (pactl works in
/// whole percents).
const VOLUME_EPSILON: f64 = 0.005;
/// How long a value we just wrote is kept from being patched back.
pub(crate) const ECHO_HOLD: Duration = Duration::from_millis(250);

mod parse;
mod state;
#[cfg(test)]
mod tests;
mod write;

pub(crate) use parse::{parse_event, parse_info, parse_sinks, parse_sources, parse_streams};
pub(crate) use state::{AudioState, DeviceRow, Held, View};
pub(crate) use write::{Pending, Write};

/// One output (sink) or input (source).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Device {
    /// The pactl name; the UI's `devId`.
    pub(crate) id: String,
    /// Human name.
    pub(crate) name: String,
    /// Lucide icon name.
    pub(crate) icon: &'static str,
    /// 0..1.
    pub(crate) volume: f64,
    pub(crate) muted: bool,
}

/// One playback stream of an application (sink input).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stream {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// Freedesktop icon name.
    pub(crate) icon: String,
    pub(crate) volume: f64,
    pub(crate) muted: bool,
}

/// The server's default devices (pactl names; empty when unknown).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Defaults {
    pub(crate) sink: String,
    pub(crate) source: String,
}

/// What a `pactl subscribe` event invalidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Sinks,
    Sources,
    Streams,
    Server,
}

/// A set of [`Class`]es.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dirty(u8);

impl Dirty {
    pub(crate) const ALL: Self = Self(0b1111);

    const fn bit(class: Class) -> u8 {
        match class {
            Class::Sinks => 1,
            Class::Sources => 2,
            Class::Streams => 4,
            Class::Server => 8,
        }
    }
    pub(crate) fn of(classes: &[Class]) -> Self {
        Self(classes.iter().fold(0, |acc, c| acc | Self::bit(*c)))
    }
    pub(crate) fn add(&mut self, other: Self) {
        self.0 |= other.0;
    }
    pub(crate) fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub(crate) fn classes(self) -> impl Iterator<Item = Class> {
        [Class::Sinks, Class::Sources, Class::Streams, Class::Server]
            .into_iter()
            .filter(move |c| self.0 & Self::bit(*c) != 0)
    }
}

/// One freshly read class.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ClassData {
    Sinks(Vec<Device>),
    Sources(Vec<Device>),
    Streams(Vec<Stream>),
    Server(Defaults),
}

/// Clamps to 0..1 and rounds to a whole percent.
pub(crate) fn round_percent(v: f64) -> f64 {
    if v.is_nan() {
        return 0.0;
    }
    (v.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// Whole percent for `pactl set-*-volume N%`.
pub(crate) fn percent(v: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = (round_percent(v) * 100.0).round() as u32;
    p
}

/// What the sound server says, class by class.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Model {
    sinks: Vec<Device>,
    sources: Vec<Device>,
    streams: Vec<Stream>,
    defaults: Defaults,
}

impl Model {
    /// Replaces one class with a fresh read.
    pub(crate) fn apply(&mut self, data: ClassData) {
        match data {
            ClassData::Sinks(v) => self.sinks = v,
            ClassData::Sources(v) => self.sources = v,
            ClassData::Streams(v) => self.streams = v,
            ClassData::Server(v) => self.defaults = v,
        }
    }

    /// Forgets everything (server gone).
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn has_sink(&self, id: &str) -> bool {
        self.sinks.iter().any(|d| d.id == id)
    }
    pub(crate) fn has_source(&self, id: &str) -> bool {
        self.sources.iter().any(|d| d.id == id)
    }
    pub(crate) fn has_stream(&self, id: i64) -> bool {
        self.streams.iter().any(|s| s.id == id)
    }

    /// The state this model reduces to.
    pub(crate) fn state(&self) -> AudioState {
        let rows = |devices: &[Device], default: &str| -> Vec<DeviceRow> {
            devices
                .iter()
                .map(|d| DeviceRow {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    icon: d.icon,
                    active: d.id == default,
                })
                .collect()
        };
        let sink = self.sinks.iter().find(|d| d.id == self.defaults.sink);
        let source = self.sources.iter().find(|d| d.id == self.defaults.source);
        AudioState {
            volume: sink.map_or(0.0, |d| d.volume),
            muted: sink.is_some_and(|d| d.muted),
            mic_volume: source.map_or(0.0, |d| d.volume),
            mic_muted: source.is_some_and(|d| d.muted),
            outputs: rows(&self.sinks, &self.defaults.sink),
            inputs: rows(&self.sources, &self.defaults.source),
            streams: self.streams.clone(),
        }
    }
}
