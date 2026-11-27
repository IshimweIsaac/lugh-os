//! What BlueZ told us, and the QML state derived from it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Value, json};

use super::{ADAPTER, BATTERY, DEVICE};
use crate::services::power::bus::{Prop, Props};

/// BlueZ `Icon` → Lucide icon name.
pub(super) fn lucide_icon(bluez: &str) -> &'static str {
    match bluez {
        "audio-headset" | "audio-headphones" => "headphones",
        "audio-card" => "speaker",
        "input-keyboard" => "keyboard",
        "input-mouse" => "mouse",
        "phone" => "smartphone",
        "computer" => "laptop",
        "input-gaming" => "gamepad-2",
        _ => "bluetooth",
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Device {
    pub(super) address: String,
    alias: String,
    icon: String,
    paired: bool,
    pub(super) connected: bool,
}

impl Device {
    fn update(&mut self, p: &Props) {
        let text = |k: &str| p.get(k).and_then(Prop::as_str).map(str::to_owned);
        if let Some(v) = text("Address") {
            self.address = v;
        }
        if let Some(v) = text("Alias") {
            self.alias = v;
        }
        if let Some(v) = text("Icon") {
            self.icon = v;
        }
        if let Some(v) = p.get("Paired").and_then(Prop::as_bool) {
            self.paired = v;
        }
        if let Some(v) = p.get("Connected").and_then(Prop::as_bool) {
            self.connected = v;
        }
    }

    fn name(&self) -> &str {
        if self.alias.is_empty() {
            &self.address
        } else {
            &self.alias
        }
    }
}

/// Everything BlueZ told us, keyed by object path, plus our in-flight work.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Model {
    /// Adapter path → powered.
    adapters: BTreeMap<String, bool>,
    devices: BTreeMap<String, Device>,
    /// Device path → battery percentage.
    batteries: BTreeMap<String, i64>,
    /// Addresses with a connect/disconnect in flight.
    pub(super) busy: BTreeSet<String>,
}

impl Model {
    /// `InterfacesAdded`, or one entry of `GetManagedObjects`.
    pub(super) fn add(&mut self, path: &str, interfaces: &HashMap<String, Props>) {
        for (interface, props) in interfaces {
            self.change(path, interface, props);
        }
    }

    /// `PropertiesChanged` (also creates the object: BlueZ sends full
    /// property sets on `InterfacesAdded`).
    pub(super) fn change(&mut self, path: &str, interface: &str, props: &Props) {
        match interface {
            ADAPTER => {
                let powered = self.adapters.entry(path.to_owned()).or_default();
                if let Some(v) = props.get("Powered").and_then(Prop::as_bool) {
                    *powered = v;
                }
            }
            DEVICE => self
                .devices
                .entry(path.to_owned())
                .or_default()
                .update(props),
            BATTERY => {
                if let Some(v) = props.get("Percentage").and_then(Prop::as_i64) {
                    self.batteries.insert(path.to_owned(), v.clamp(0, 100));
                }
            }
            _ => {}
        }
    }

    /// `InterfacesRemoved`.
    pub(super) fn remove(&mut self, path: &str, interfaces: &[String]) {
        for interface in interfaces {
            match interface.as_str() {
                ADAPTER => {
                    self.adapters.remove(path);
                }
                DEVICE => {
                    if let Some(d) = self.devices.remove(path) {
                        self.busy.remove(&d.address);
                    }
                    self.batteries.remove(path);
                }
                BATTERY => {
                    self.batteries.remove(path);
                }
                _ => {}
            }
        }
    }

    /// The adapter calls go to (the first one, `hci0` on nearly every machine).
    pub(super) fn adapter(&self) -> Option<&str> {
        self.adapters.keys().next().map(String::as_str)
    }

    pub(super) fn device_by_address(&self, address: &str) -> Option<(&str, &Device)> {
        self.devices
            .iter()
            .find(|(_, d)| d.address == address)
            .map(|(p, d)| (p.as_str(), d))
    }

    /// The QML state.
    pub(super) fn view(&self) -> Value {
        let mut shown: Vec<(&String, &Device)> = self
            .devices
            .iter()
            .filter(|(_, d)| (d.paired || d.connected) && !d.address.is_empty())
            .collect();
        shown.sort_by_cached_key(|&(_, d)| {
            (!d.connected, d.name().to_lowercase(), d.address.as_str())
        });
        let devices: Vec<Value> = shown
            .into_iter()
            .map(|(path, d)| {
                json!({
                    "address": d.address,
                    "name": d.name(),
                    "icon": lucide_icon(&d.icon),
                    "paired": d.paired,
                    "connected": d.connected,
                    "battery": self.batteries.get(path).copied().unwrap_or(-1),
                    "busy": self.busy.contains(&d.address),
                })
            })
            .collect();
        json!({
            "available": !self.adapters.is_empty(),
            "enabled": self.adapters.values().next().copied().unwrap_or(false),
            "devices": devices,
        })
    }
}
