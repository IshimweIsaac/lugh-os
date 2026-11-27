//! The pure core of `power`: UPower and power-profiles-daemon properties to
//! the UI state, and the time-text throttle.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::bus::{Prop, Props};

/// Profiles in the order the UI shows them.
pub(super) const KNOWN_PROFILES: [&str; 3] = ["power-saver", "balanced", "performance"];
const TIME_TEXT_INTERVAL: Duration = Duration::from_secs(60);

/// The UPower properties we read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Battery {
    pub(super) present: bool,
    pub(super) kind: i64,
    pub(super) percentage: f64,
    pub(super) state: i64,
    pub(super) time_to_empty: i64,
    pub(super) time_to_full: i64,
}

pub(super) const TYPE_BATTERY: i64 = 2;
pub(super) const STATE_CHARGING: i64 = 1;
pub(super) const STATE_DISCHARGING: i64 = 2;
pub(super) const STATE_FULLY_CHARGED: i64 = 4;
pub(super) const STATE_PENDING_CHARGE: i64 = 5;

impl Battery {
    pub(super) fn from_props(p: &Props) -> Self {
        let int = |k: &str| p.get(k).and_then(Prop::as_i64).unwrap_or(0);
        Self {
            present: p.get("IsPresent").and_then(Prop::as_bool).unwrap_or(false),
            kind: int("Type"),
            percentage: p.get("Percentage").and_then(Prop::as_f64).unwrap_or(0.0),
            state: int("State"),
            time_to_empty: int("TimeToEmpty"),
            time_to_full: int("TimeToFull"),
        }
    }
}

/// What the UI shows of the battery.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct BatteryView {
    pub(super) has_battery: bool,
    pub(super) percent: i64,
    pub(super) charging: bool,
    pub(super) time: String,
}

/// `"3 h 40 min"`, `"2 h"`, `"25 min"`; `""` when unknown (≤ 0).
pub(super) fn format_duration(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let minutes = ((secs + 30) / 60).max(1);
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub(super) fn battery_view(b: &Battery) -> BatteryView {
    let has_battery = b.present && b.kind == TYPE_BATTERY;
    if !has_battery {
        return BatteryView::default();
    }
    let time = match b.state {
        STATE_CHARGING => format_duration(b.time_to_full),
        STATE_DISCHARGING => format_duration(b.time_to_empty),
        _ => String::new(),
    };
    #[allow(clippy::cast_possible_truncation)]
    let percent = b.percentage.clamp(0.0, 100.0).round() as i64;
    BatteryView {
        has_battery,
        percent,
        charging: matches!(
            b.state,
            STATE_CHARGING | STATE_FULLY_CHARGED | STATE_PENDING_CHARGE
        ),
        time,
    }
}

/// Lets the time text change at most once per [`TIME_TEXT_INTERVAL`], except
/// when it appears, disappears or the charging direction flips.
#[derive(Debug, Default)]
pub(super) struct Throttle {
    shown: BatteryView,
    time_set_at: Option<Instant>,
}

impl Throttle {
    pub(super) fn reduce(&mut self, mut new: BatteryView, now: Instant) -> BatteryView {
        let urgent = new.has_battery != self.shown.has_battery
            || new.charging != self.shown.charging
            || new.time.is_empty()
            || self.shown.time.is_empty();
        let due = self
            .time_set_at
            .is_none_or(|t| now.duration_since(t) >= TIME_TEXT_INTERVAL);
        if new.time != self.shown.time {
            if urgent || due {
                self.time_set_at = Some(now);
            } else {
                new.time.clone_from(&self.shown.time);
            }
        }
        self.shown = new.clone();
        new
    }
}

/// Active profile and the daemon's list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Profiles {
    pub(super) active: String,
    pub(super) list: Vec<String>,
}

impl Profiles {
    pub(super) fn from_props(p: &Props) -> Self {
        Self {
            active: p
                .get("ActiveProfile")
                .and_then(Prop::as_str)
                .unwrap_or_default()
                .to_owned(),
            list: match p.get("Profiles") {
                Some(Prop::List(l)) => l.clone(),
                _ => Vec::new(),
            },
        }
    }
}

/// The daemon's profiles in UI order (unknown ones dropped).
pub(super) fn ordered_profiles(list: &[String]) -> Vec<&'static str> {
    KNOWN_PROFILES
        .into_iter()
        .filter(|k| list.iter().any(|p| p == k))
        .collect()
}

pub(super) fn profiles_view(p: Option<&Profiles>) -> Value {
    match p {
        Some(p) if !p.active.is_empty() => {
            json!({ "profile": p.active, "profiles": ordered_profiles(&p.list) })
        }
        _ => json!({ "profile": "balanced", "profiles": [] }),
    }
}

pub(super) fn initial_state() -> Value {
    json!({
        "hasBattery": false,
        "batteryPercent": 0,
        "charging": false,
        "timeRemaining": "",
        "profile": "balanced",
        "profiles": [],
    })
}
