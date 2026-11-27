//! Views become patches: only changed keys, strength noise damped.

use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use super::networks::{Network, sort_networks};

/// A strength must move by at least this much to be published.
const STRENGTH_STEP: u8 = 5;
/// Strength-only patches are at least this far apart.
pub(super) const STRENGTH_INTERVAL: Duration = Duration::from_secs(2);

/// `Services.network` as typed fields.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::services::network) struct View {
    pub wifi_available: bool,
    pub wifi_enabled: bool,
    pub airplane_mode: bool,
    pub wired: bool,
    pub connected: bool,
    pub ssid: String,
    pub strength: u8,
    pub scanning: bool,
    pub connecting_ssid: String,
    pub last_error: String,
    pub networks: Vec<Network>,
}

impl View {
    fn fields(&self) -> [(&'static str, Value); 11] {
        [
            ("wifiAvailable", self.wifi_available.into()),
            ("wifiEnabled", self.wifi_enabled.into()),
            ("airplaneMode", self.airplane_mode.into()),
            ("wired", self.wired.into()),
            ("connected", self.connected.into()),
            ("ssid", self.ssid.as_str().into()),
            ("strength", self.strength.into()),
            ("scanning", self.scanning.into()),
            ("connectingSsid", self.connecting_ssid.as_str().into()),
            ("lastError", self.last_error.as_str().into()),
            (
                "networks",
                Value::Array(self.networks.iter().map(Network::to_json).collect()),
            ),
        ]
    }

    /// The full state object.
    pub(in crate::services::network) fn to_json(&self) -> Value {
        Value::Object(
            self.fields()
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        )
    }

    /// Keys of `self` that differ from `old`, plus the `force`d ones.
    pub(super) fn diff(&self, old: &Self, force: &[&str]) -> Map<String, Value> {
        self.fields()
            .into_iter()
            .zip(old.fields())
            .filter(|((k, new), (_, old))| new != old || force.contains(k))
            .map(|((k, new), _)| (k.to_owned(), new))
            .collect()
    }

    /// Same state apart from signal strengths and what follows from them
    /// (row order, rows appearing or leaving).
    fn differs_only_by_signal(&self, old: &Self) -> bool {
        let rest = |v: &Self| Self {
            strength: 0,
            networks: Vec::new(),
            ..v.clone()
        };
        let connected_row = |v: &Self| {
            v.networks
                .iter()
                .find(|n| n.connected)
                .map(|n| n.ssid.clone())
        };
        rest(self) == rest(old) && connected_row(self) == connected_row(old)
    }
}

fn damp(new: u8, old: u8) -> u8 {
    if new.abs_diff(old) < STRENGTH_STEP {
        old
    } else {
        new
    }
}

/// Decides what reaches the UI and when.
#[derive(Debug, Default)]
pub(in crate::services::network) struct Publisher {
    published: View,
    last_signal_patch: Option<Instant>,
}

impl Publisher {
    /// The state the UI has (what a snapshot returns).
    pub(in crate::services::network) fn published(&self) -> &View {
        &self.published
    }

    /// Compares `next` with the published state. Returns the patch to send
    /// now (if any) and, when a strength-only change is being held back, how
    /// long until `update` should be called again.
    pub(in crate::services::network) fn update(
        &mut self,
        mut next: View,
        now: Instant,
        force: &[&str],
    ) -> (Option<Map<String, Value>>, Option<Duration>) {
        // Damp noise: a strength keeps its published value until it has moved
        // by a full step, so neither values nor ordering flap.
        let old = &self.published;
        if next.ssid == old.ssid {
            next.strength = damp(next.strength, old.strength);
        }
        for row in &mut next.networks {
            if let Some(prev) = old.networks.iter().find(|n| n.ssid == row.ssid) {
                row.strength = damp(row.strength, prev.strength);
            }
        }
        sort_networks(&mut next.networks);

        let patch = next.diff(old, force);
        if patch.is_empty() {
            return (None, None);
        }
        let signal_only = force.is_empty() && next.differs_only_by_signal(old);
        if signal_only
            && let Some(last) = self.last_signal_patch
            && let Some(wait) = STRENGTH_INTERVAL.checked_sub(now.saturating_duration_since(last))
            && !wait.is_zero()
        {
            return (None, Some(wait));
        }
        if patch.contains_key("strength") || patch.contains_key("networks") {
            self.last_signal_patch = Some(now);
        }
        self.published = next;
        (Some(patch), None)
    }
}
