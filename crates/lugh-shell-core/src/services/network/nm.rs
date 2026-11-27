//! The D-Bus side of `Services.network`: NetworkManager on the system bus
//! (plus BlueZ adapters for airplane mode). Thin on purpose: it turns signals
//! into [`Input`]s and [`Request`]s into method calls; every decision lives in
//! [`super::model`].

use std::collections::HashMap;
use std::time::Duration;

use zbus::Connection;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use super::Backend;
use super::model::{Input, Request};

mod parse;
mod watch;

pub(super) use watch::watch;

use parse::{as_bool, as_string, new_profile, prop};

const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
const IF_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const IF_WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const IF_AP: &str = "org.freedesktop.NetworkManager.AccessPoint";
const IF_SETTINGS: &str = "org.freedesktop.NetworkManager.Settings";
const IF_PROFILE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const IF_PROPS: &str = "org.freedesktop.DBus.Properties";
const IF_DBUS: &str = "org.freedesktop.DBus";
const BLUEZ: &str = "org.bluez";
const IF_ADAPTER: &str = "org.bluez.Adapter1";

const DEVICE_TYPE_WIFI: u32 = 2;
const SEC_WIFI: &str = "802-11-wireless";
const SEC_WIFI_SECURITY: &str = "802-11-wireless-security";

/// Signals queued per subscription while the watcher is busy.
const QUEUE: usize = 256;
/// Pause before reconnecting to a system bus that went away.
const BUS_RETRY: Duration = Duration::from_secs(30);

type Props = HashMap<String, OwnedValue>;
type Settings = HashMap<String, Props>;

fn object_path(path: &str) -> zbus::Result<ObjectPath<'_>> {
    ObjectPath::try_from(path).map_err(zbus::Error::from)
}

async fn get_all(conn: &Connection, dest: &str, path: &str, iface: &str) -> zbus::Result<Props> {
    conn.call_method(Some(dest), path, Some(IF_PROPS), "GetAll", &(iface,))
        .await?
        .body()
        .deserialize()
}

async fn get(conn: &Connection, path: &str, iface: &str, name: &str) -> zbus::Result<OwnedValue> {
    conn.call_method(Some(NM), path, Some(IF_PROPS), "Get", &(iface, name))
        .await?
        .body()
        .deserialize()
}

async fn set_bool(
    conn: &Connection,
    dest: &str,
    path: &str,
    iface: &str,
    name: &str,
    on: bool,
) -> zbus::Result<()> {
    conn.call_method(
        Some(dest),
        path,
        Some(IF_PROPS),
        "Set",
        &(iface, name, Value::from(on)),
    )
    .await
    .map(drop)
}

async fn profile_settings(conn: &Connection, path: &str) -> zbus::Result<Settings> {
    conn.call_method(Some(NM), path, Some(IF_PROFILE), "GetSettings", &())
        .await?
        .body()
        .deserialize()
}

/// The real backend. Holds the system bus connection, made on first use and
/// dropped when the bus goes away.
#[derive(Debug, Default)]
pub(super) struct Nm {
    conn: tokio::sync::Mutex<Option<Connection>>,
}

impl Nm {
    async fn conn(&self) -> zbus::Result<Connection> {
        let mut slot = self.conn.lock().await;
        if let Some(c) = slot.as_ref() {
            return Ok(c.clone());
        }
        let c = Connection::system().await?;
        *slot = Some(c.clone());
        Ok(c)
    }

    async fn forget_conn(&self) {
        *self.conn.lock().await = None;
    }

    async fn exec(&self, req: Request) -> zbus::Result<Vec<Input>> {
        let conn = self.conn().await?;
        match req {
            Request::SetWireless(on) => {
                set_bool(&conn, NM, NM_PATH, NM, "WirelessEnabled", on).await?;
            }
            Request::Scan { device } => {
                let options: HashMap<&str, Value<'_>> = HashMap::new();
                conn.call_method(
                    Some(NM),
                    device.as_str(),
                    Some(IF_WIRELESS),
                    "RequestScan",
                    &(options,),
                )
                .await?;
            }
            Request::Activate {
                device,
                profile,
                ap,
                psk,
                ..
            } => {
                if let Some(psk) = psk
                    && let Err(e) = update_psk(&conn, &profile, &psk).await
                {
                    tracing::warn!(%e, "could not update the saved Wi-Fi password");
                }
                let body = (
                    object_path(&profile)?,
                    object_path(&device)?,
                    object_path(&ap)?,
                );
                conn.call_method(Some(NM), NM_PATH, Some(NM), "ActivateConnection", &body)
                    .await?;
            }
            Request::AddAndActivate {
                attempt,
                device,
                ap,
                ssid,
                security,
                psk,
            } => {
                let body = (
                    new_profile(&ssid, security, &psk),
                    object_path(&device)?,
                    object_path(&ap)?,
                );
                let reply = conn
                    .call_method(
                        Some(NM),
                        NM_PATH,
                        Some(NM),
                        "AddAndActivateConnection",
                        &body,
                    )
                    .await?;
                let (path, _active): (OwnedObjectPath, OwnedObjectPath) =
                    reply.body().deserialize()?;
                return Ok(vec![Input::ProfileCreated {
                    attempt,
                    path: path.as_str().to_owned(),
                }]);
            }
            Request::DeleteProfile(path) => {
                conn.call_method(Some(NM), path.as_str(), Some(IF_PROFILE), "Delete", &())
                    .await?;
            }
            Request::Disconnect { device } => {
                conn.call_method(
                    Some(NM),
                    device.as_str(),
                    Some(IF_DEVICE),
                    "Disconnect",
                    &(),
                )
                .await?;
            }
            Request::BluetoothOff => {
                return Ok(vec![Input::BluetoothWasOn(bluetooth_off(&conn).await)]);
            }
            Request::BluetoothOn(adapters) => {
                for a in adapters {
                    if let Err(e) = set_bool(&conn, BLUEZ, &a, IF_ADAPTER, "Powered", true).await {
                        tracing::debug!(%e, adapter = %a, "could not power Bluetooth on");
                    }
                }
            }
        }
        Ok(Vec::new())
    }
}

impl Backend for Nm {
    async fn run(&self, req: Request) -> Vec<Input> {
        // What the machine must hear when the request is refused.
        let on_error = match &req {
            Request::SetWireless(_) => None, // the real value, read below
            Request::Scan { .. } => Some(Input::ScanFailed),
            Request::Activate { attempt, .. } | Request::AddAndActivate { attempt, .. } => {
                Some(Input::ActivateFailed { attempt: *attempt })
            }
            Request::BluetoothOff => Some(Input::BluetoothWasOn(Vec::new())),
            _ => None,
        };
        let was_set_wireless = matches!(req, Request::SetWireless(_));
        match self.exec(req).await {
            Ok(inputs) => inputs,
            Err(e) => {
                tracing::debug!(%e, "network request failed");
                if was_set_wireless
                    && let Ok(conn) = self.conn().await
                    && let Ok(v) = get(&conn, NM_PATH, NM, "WirelessEnabled").await
                    && let Some(on) = as_bool(&v)
                {
                    return vec![Input::WirelessEnabled(on)];
                }
                on_error.into_iter().collect()
            }
        }
    }
}

/// Stores a new password in a saved WPA-personal profile.
async fn update_psk(conn: &Connection, profile: &str, psk: &str) -> zbus::Result<()> {
    let mut settings = profile_settings(conn, profile).await?;
    let Some(sec) = settings.get_mut(SEC_WIFI_SECURITY) else {
        return Ok(());
    };
    let key_mgmt = prop(sec, "key-mgmt", as_string).unwrap_or_default();
    if key_mgmt != "wpa-psk" && key_mgmt != "sae" {
        return Ok(());
    }
    let value = OwnedValue::try_from(Value::from(psk)).map_err(zbus::Error::from)?;
    sec.insert("psk".to_owned(), value);
    // The password lives in the profile, not in a secret agent's keyring.
    sec.remove("psk-flags");
    conn.call_method(Some(NM), profile, Some(IF_PROFILE), "Update", &(settings,))
        .await
        .map(drop)
}

/// Powers off every Bluetooth adapter and returns those that were on.
/// No BlueZ, no adapters: an empty list.
async fn bluetooth_off(conn: &Connection) -> Vec<String> {
    type Objects = HashMap<OwnedObjectPath, HashMap<String, Props>>;
    let objects: Objects = match conn
        .call_method(
            Some(BLUEZ),
            "/",
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .await
        .and_then(|m| m.body().deserialize())
    {
        Ok(o) => o,
        Err(e) => {
            tracing::debug!(%e, "no BlueZ; airplane mode covers Wi-Fi only");
            return Vec::new();
        }
    };
    let mut was_on = Vec::new();
    for (path, ifaces) in &objects {
        let powered = ifaces
            .get(IF_ADAPTER)
            .and_then(|p| prop(p, "Powered", as_bool));
        if powered == Some(true) {
            match set_bool(conn, BLUEZ, path.as_str(), IF_ADAPTER, "Powered", false).await {
                Ok(()) => was_on.push(path.as_str().to_owned()),
                Err(e) => tracing::debug!(%e, "could not power Bluetooth off"),
            }
        }
    }
    was_on
}
