//! Follows NetworkManager's signals and turns them into [`Input`]s.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use futures_util::stream::{StreamExt, select_all};
use tokio::sync::mpsc::UnboundedSender;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, MatchRule, Message, MessageStream};

use super::parse::{
    ap_from, as_bool, as_i64, as_object, as_paths, as_string, as_u8, as_u32, profile_ssid, prop,
};
use super::{
    BUS_RETRY, DEVICE_TYPE_WIFI, IF_AP, IF_DBUS, IF_DEVICE, IF_PROFILE, IF_PROPS, IF_SETTINGS,
    IF_WIRELESS, NM, NM_PATH, Nm, Props, QUEUE, SETTINGS_PATH, get, get_all, profile_settings,
};
use crate::services::network::model::{DeviceFacts, Input, Loaded};

fn rules() -> zbus::Result<Vec<MatchRule<'static>>> {
    let signal = || MatchRule::builder().msg_type(zbus::message::Type::Signal);
    let mut rules = vec![
        signal()
            .sender(IF_DBUS)?
            .interface(IF_DBUS)?
            .member("NameOwnerChanged")?
            .arg(0, NM)?
            .build(),
        signal()
            .sender(NM)?
            .interface(IF_DEVICE)?
            .member("StateChanged")?
            .build(),
    ];
    // Only the interfaces we read: no wake-ups for IP configs, statistics, …
    for iface in [NM, IF_WIRELESS, IF_AP] {
        rules.push(
            signal()
                .sender(NM)?
                .interface(IF_PROPS)?
                .member("PropertiesChanged")?
                .arg(0, iface)?
                .build(),
        );
    }
    for member in ["DeviceAdded", "DeviceRemoved"] {
        rules.push(signal().sender(NM)?.interface(NM)?.member(member)?.build());
    }
    for iface in [IF_SETTINGS, IF_PROFILE] {
        rules.push(signal().sender(NM)?.interface(iface)?.build());
    }
    Ok(rules)
}

/// Follows NetworkManager for as long as the service lives: loads the facts,
/// then forwards changes. Survives NetworkManager and bus restarts.
pub(in crate::services::network) async fn watch(nm: Arc<Nm>, tx: UnboundedSender<Input>) {
    while !tx.is_closed() {
        match nm.conn().await {
            Ok(conn) => {
                if let Err(e) = follow(&conn, &tx).await {
                    tracing::warn!(%e, "lost the system bus; reconnecting");
                }
                nm.forget_conn().await;
                let _ = tx.send(Input::Gone);
            }
            Err(e) => tracing::debug!(%e, "no system bus yet"),
        }
        tokio::time::sleep(BUS_RETRY).await;
    }
}

async fn follow(conn: &Connection, tx: &UnboundedSender<Input>) -> zbus::Result<()> {
    let mut streams = Vec::new();
    for rule in rules()? {
        streams.push(MessageStream::for_match_rule(rule, conn, Some(QUEUE)).await?);
    }
    let mut signals = select_all(streams);
    let mut w = Watcher {
        conn,
        tx,
        device: None,
        aps: HashSet::new(),
        profiles: HashMap::new(),
    };
    w.reload().await;
    while let Some(msg) = signals.next().await {
        w.on_signal(&msg?).await;
        if tx.is_closed() {
            break;
        }
    }
    Ok(())
}

struct Watcher<'a> {
    conn: &'a Connection,
    tx: &'a UnboundedSender<Input>,
    /// The Wi-Fi device we follow.
    device: Option<String>,
    /// Its access points, as far as the machine knows them.
    aps: HashSet<String>,
    /// Saved Wi-Fi profiles: object path → SSID.
    profiles: HashMap<String, String>,
}

impl Watcher<'_> {
    fn send(&self, input: Input) {
        let _ = self.tx.send(input);
    }

    async fn reload(&mut self) {
        match self.load().await {
            Ok(loaded) => self.send(Input::Loaded(Box::new(loaded))),
            Err(e) => {
                // Usually: NetworkManager is not running. NameOwnerChanged
                // brings us back here when it starts.
                tracing::debug!(%e, "NetworkManager unavailable");
                self.device = None;
                self.aps.clear();
                self.profiles.clear();
                self.send(Input::Gone);
            }
        }
    }

    async fn load(&mut self) -> zbus::Result<Loaded> {
        let conn = self.conn;
        let manager = get_all(conn, NM, NM_PATH, NM).await?;
        let mut loaded = Loaded {
            wireless_enabled: prop(&manager, "WirelessEnabled", as_bool).unwrap_or(false),
            primary_type: prop(&manager, "PrimaryConnectionType", as_string).unwrap_or_default(),
            ..Loaded::default()
        };
        self.device = None;
        self.aps.clear();
        for path in manager
            .get("Devices")
            .map(|v| as_paths(v))
            .unwrap_or_default()
        {
            let kind = get(conn, &path, IF_DEVICE, "DeviceType").await;
            if kind.ok().as_deref().and_then(as_u32) == Some(DEVICE_TYPE_WIFI) {
                self.device = Some(path);
                break;
            }
        }
        if let Some(path) = self.device.clone() {
            let state = get(conn, &path, IF_DEVICE, "State").await?;
            let wifi = get_all(conn, NM, &path, IF_WIRELESS).await?;
            loaded.device = Some(DeviceFacts {
                path,
                state: as_u32(&state).unwrap_or(0),
                active_ap: prop(&wifi, "ActiveAccessPoint", as_object),
                last_scan: prop(&wifi, "LastScan", as_i64).unwrap_or(-1),
            });
            for ap in wifi
                .get("AccessPoints")
                .map(|v| as_paths(v))
                .unwrap_or_default()
            {
                // An AP can vanish between the list and the read: skip it.
                if let Ok(props) = get_all(conn, NM, &ap, IF_AP).await {
                    loaded.aps.push((ap.clone(), ap_from(&props)));
                    self.aps.insert(ap);
                }
            }
        }
        self.profiles.clear();
        let list: Vec<OwnedObjectPath> = conn
            .call_method(
                Some(NM),
                SETTINGS_PATH,
                Some(IF_SETTINGS),
                "ListConnections",
                &(),
            )
            .await?
            .body()
            .deserialize()?;
        for path in list {
            self.read_profile(path.as_str()).await;
        }
        loaded.known = self.known();
        Ok(loaded)
    }

    /// Caches one saved profile (profiles of other kinds are skipped).
    async fn read_profile(&mut self, path: &str) {
        self.profiles.remove(path);
        match profile_settings(self.conn, path).await {
            Ok(s) => {
                if let Some(ssid) = profile_ssid(&s) {
                    self.profiles.insert(path.to_owned(), ssid);
                }
            }
            Err(e) => tracing::debug!(%e, path, "unreadable connection profile"),
        }
    }

    fn known(&self) -> HashMap<String, String> {
        self.profiles
            .iter()
            .map(|(path, ssid)| (ssid.clone(), path.clone()))
            .collect()
    }

    async fn on_signal(&mut self, msg: &Message) {
        let header = msg.header();
        let iface = header.interface().map_or("", |i| i.as_str());
        let member = header.member().map_or("", |m| m.as_str());
        let path = header.path().map_or("", |p| p.as_str());
        let body = msg.body();
        match (iface, member) {
            (IF_DBUS, "NameOwnerChanged") => {
                let Ok((_, _, owner)) = body.deserialize::<(String, String, String)>() else {
                    return;
                };
                if owner.is_empty() {
                    self.device = None;
                    self.aps.clear();
                    self.profiles.clear();
                    self.send(Input::Gone);
                } else {
                    self.reload().await;
                }
            }
            (IF_PROPS, "PropertiesChanged") => {
                if let Ok((iface, changed, _)) = body.deserialize::<(String, Props, Vec<String>)>()
                {
                    self.on_properties(path, &iface, &changed).await;
                }
            }
            (IF_DEVICE, "StateChanged") if self.device.as_deref() == Some(path) => {
                if let Ok((new, old, reason)) = body.deserialize::<(u32, u32, u32)>() {
                    self.send(Input::DeviceState { new, old, reason });
                }
            }
            (NM, "DeviceAdded" | "DeviceRemoved") => {
                // Virtual devices come and go all day: only a Wi-Fi device
                // appearing, or ours leaving, is worth a reload.
                let Ok(device) = body.deserialize::<OwnedObjectPath>() else {
                    return;
                };
                let ours = self.device.as_deref() == Some(device.as_str());
                if (member == "DeviceRemoved" && ours)
                    || (member == "DeviceAdded" && self.device.is_none())
                {
                    self.reload().await;
                }
            }
            (IF_SETTINGS, "NewConnection") => {
                if let Ok(profile) = body.deserialize::<OwnedObjectPath>() {
                    self.read_profile(profile.as_str()).await;
                    self.send(Input::Known(self.known()));
                }
            }
            (IF_SETTINGS, "ConnectionRemoved") => {
                if let Ok(profile) = body.deserialize::<OwnedObjectPath>()
                    && self.profiles.remove(profile.as_str()).is_some()
                {
                    self.send(Input::Known(self.known()));
                }
            }
            (IF_PROFILE, "Updated") => {
                let before = self.profiles.get(path).cloned();
                self.read_profile(path).await;
                if before.as_ref() != self.profiles.get(path) {
                    self.send(Input::Known(self.known()));
                }
            }
            (IF_PROFILE, "Removed") if self.profiles.remove(path).is_some() => {
                self.send(Input::Known(self.known()));
            }
            _ => {}
        }
    }

    async fn on_properties(&mut self, path: &str, iface: &str, changed: &Props) {
        match iface {
            NM if path == NM_PATH => {
                if let Some(on) = prop(changed, "WirelessEnabled", as_bool) {
                    self.send(Input::WirelessEnabled(on));
                }
                if let Some(t) = prop(changed, "PrimaryConnectionType", as_string) {
                    self.send(Input::PrimaryType(t));
                }
            }
            IF_WIRELESS if self.device.as_deref() == Some(path) => {
                if let Some(list) = changed.get("AccessPoints") {
                    self.sync_aps(as_paths(list)).await;
                }
                if let Some(ap) = changed.get("ActiveAccessPoint") {
                    self.send(Input::ActiveAp(as_object(ap)));
                }
                if let Some(t) = prop(changed, "LastScan", as_i64) {
                    self.send(Input::LastScan(t));
                }
            }
            IF_AP if self.aps.contains(path) => {
                let identity = ["Ssid", "Flags", "WpaFlags", "RsnFlags"];
                if identity.iter().any(|k| changed.contains_key(*k)) {
                    if let Ok(props) = get_all(self.conn, NM, path, IF_AP).await {
                        self.send(Input::ApUpsert(path.to_owned(), ap_from(&props)));
                    }
                } else if let Some(s) = prop(changed, "Strength", as_u8) {
                    self.send(Input::ApStrength(path.to_owned(), s));
                }
            }
            _ => {}
        }
    }

    /// Reads the access points that are new in `paths`, forgets the others.
    async fn sync_aps(&mut self, paths: Vec<String>) {
        for path in &paths {
            if !self.aps.contains(path)
                && let Ok(props) = get_all(self.conn, NM, path, IF_AP).await
            {
                self.send(Input::ApUpsert(path.clone(), ap_from(&props)));
            }
        }
        self.aps = paths.iter().cloned().collect();
        self.send(Input::ApPaths(paths));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_rules_build() {
        assert_eq!(rules().map(|r| r.len()).unwrap_or(0), 9);
    }
}
