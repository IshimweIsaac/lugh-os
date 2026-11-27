//! Changes for the sound server, queued per target.

use super::percent;

/// A change to make on the sound server.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Write {
    Volume(f64),
    Muted(bool),
    MicVolume(f64),
    MicMuted(bool),
    Output(String),
    Input(String),
    StreamVolume(i64, f64),
    StreamMuted(i64, bool),
}

/// Writes with the same slot replace each other while they wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Volume,
    Muted,
    MicVolume,
    MicMuted,
    Output,
    Input,
    StreamVolume(i64),
    StreamMuted(i64),
}

impl Write {
    fn slot(&self) -> Slot {
        match self {
            Self::Volume(_) => Slot::Volume,
            Self::Muted(_) => Slot::Muted,
            Self::MicVolume(_) => Slot::MicVolume,
            Self::MicMuted(_) => Slot::MicMuted,
            Self::Output(_) => Slot::Output,
            Self::Input(_) => Slot::Input,
            Self::StreamVolume(id, _) => Slot::StreamVolume(*id),
            Self::StreamMuted(id, _) => Slot::StreamMuted(*id),
        }
    }

    /// The `pactl` arguments for this write.
    pub(crate) fn pactl_args(&self) -> Vec<String> {
        let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
        let pct = |v: f64| format!("{}%", percent(v));
        let (verb, target, value) = match self {
            Self::Volume(v) => ("set-sink-volume", "@DEFAULT_SINK@".to_owned(), pct(*v)),
            Self::Muted(m) => ("set-sink-mute", "@DEFAULT_SINK@".to_owned(), flag(*m)),
            Self::MicVolume(v) => ("set-source-volume", "@DEFAULT_SOURCE@".to_owned(), pct(*v)),
            Self::MicMuted(m) => ("set-source-mute", "@DEFAULT_SOURCE@".to_owned(), flag(*m)),
            Self::Output(id) => return vec!["set-default-sink".to_owned(), id.clone()],
            Self::Input(id) => return vec!["set-default-source".to_owned(), id.clone()],
            Self::StreamVolume(id, v) => ("set-sink-input-volume", id.to_string(), pct(*v)),
            Self::StreamMuted(id, m) => ("set-sink-input-mute", id.to_string(), flag(*m)),
        };
        vec![verb.to_owned(), target, value]
    }
}

/// Writes waiting for the writer: one per slot, the last value wins, the
/// order of first arrival is kept.
#[derive(Debug, Default)]
pub(crate) struct Pending(Vec<Write>);

impl Pending {
    pub(crate) fn push(&mut self, write: Write) {
        let slot = write.slot();
        match self.0.iter_mut().find(|w| w.slot() == slot) {
            Some(w) => *w = write,
            None => self.0.push(write),
        }
    }
    pub(crate) fn take(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.0)
    }
}
