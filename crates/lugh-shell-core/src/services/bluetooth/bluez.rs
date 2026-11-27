//! The real BlueZ: calls, the initial read, signals and the session loop.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use futures_util::{FutureExt, StreamExt};
use tokio::sync::mpsc;
use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use super::model::Model;
use super::{ADAPTER, BATTERY, BLUEZ, BtIo, Cmd, DEVICE, Engine, OBJECT_MANAGER, OpResult};
use crate::services::power::bus::{self, Props, Published};

#[derive(Debug, Clone)]
struct SysIo(Connection);

impl BtIo for SysIo {
    fn set_powered(&self, adapter: &str, on: bool) -> BoxFuture<'static, OpResult> {
        let (conn, adapter) = (self.0.clone(), adapter.to_owned());
        async move {
            bus::set_prop(&conn, BLUEZ, &adapter, ADAPTER, "Powered", on.into())
                .await
                .map_err(|e| e.to_string())
        }
        .boxed()
    }

    fn set_connected(&self, device: &str, connect: bool) -> BoxFuture<'static, OpResult> {
        let (conn, device) = (self.0.clone(), device.to_owned());
        let method = if connect { "Connect" } else { "Disconnect" };
        async move {
            conn.call_method(Some(BLUEZ), device.as_str(), Some(DEVICE), method, &())
                .await
                .map(drop)
                .map_err(|e| e.to_string())
        }
        .boxed()
    }
}

type RawInterfaces = HashMap<String, HashMap<String, OwnedValue>>;

fn convert(raw: &RawInterfaces) -> HashMap<String, Props> {
    raw.iter()
        .map(|(k, v)| (k.clone(), bus::props(v)))
        .collect()
}

/// Reads every BlueZ object into a fresh model.
async fn load(conn: &Connection) -> zbus::Result<Model> {
    let reply = conn
        .call_method(
            Some(BLUEZ),
            "/",
            Some(OBJECT_MANAGER),
            "GetManagedObjects",
            &(),
        )
        .await?;
    let objects: HashMap<OwnedObjectPath, RawInterfaces> = reply.body().deserialize()?;
    let mut model = Model::default();
    for (path, interfaces) in &objects {
        model.add(path.as_str(), &convert(interfaces));
    }
    Ok(model)
}

/// Applies one BlueZ signal. Returns `true` when BlueZ (re)appeared and must
/// be read from scratch.
fn apply_signal<I: BtIo>(engine: &mut Engine<I>, msg: &zbus::Message) -> bool {
    let header = msg.header();
    let member = header.member().map(|m| m.as_str()).unwrap_or_default();
    let path = header.path().map(|p| p.as_str()).unwrap_or_default();
    let body = msg.body();
    match member {
        "NameOwnerChanged" => {
            if let Some((_, _, new_owner)) = bus::owner_change(msg) {
                engine.reset();
                return !new_owner.is_empty();
            }
        }
        "InterfacesAdded" => {
            if let Ok((path, interfaces)) = body.deserialize::<(OwnedObjectPath, RawInterfaces)>() {
                engine.model.add(path.as_str(), &convert(&interfaces));
            }
        }
        "InterfacesRemoved" => {
            if let Ok((path, interfaces)) = body.deserialize::<(OwnedObjectPath, Vec<String>)>() {
                engine.model.remove(path.as_str(), &interfaces);
            }
        }
        "PropertiesChanged" => {
            if let Ok((interface, changed, _)) =
                body.deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
            {
                engine.model.change(path, &interface, &bus::props(&changed));
            }
        }
        _ => {}
    }
    engine.publish();
    false
}

/// One system-bus session. `Ok(())` = the service was dropped.
async fn session(
    rx: &mut mpsc::UnboundedReceiver<Cmd>,
    published: &Arc<Published>,
) -> zbus::Result<()> {
    let conn = Connection::system().await?;
    let object_manager = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BLUEZ)?
        .interface(OBJECT_MANAGER)?
        .build();
    let mut stream = bus::signals(
        &conn,
        vec![
            bus::owner_rule(BLUEZ)?,
            object_manager,
            bus::props_rule(BLUEZ, "/org/bluez/*", ADAPTER)?,
            bus::props_rule(BLUEZ, "/org/bluez/*", DEVICE)?,
            bus::props_rule(BLUEZ, "/org/bluez/*", BATTERY)?,
        ],
    )
    .await?;
    let mut engine = Engine::new(SysIo(conn.clone()), Arc::clone(published));
    // Never auto-start BlueZ: a machine without Bluetooth keeps it off.
    let mut reload = bus::has_owner(&conn, BLUEZ).await;
    loop {
        if std::mem::take(&mut reload) {
            match load(&conn).await {
                Ok(model) => engine.model = model,
                Err(e) => tracing::debug!(%e, "BlueZ not readable yet"),
            }
            engine.publish();
        }
        tokio::select! {
            msg = stream.next() => {
                let Some(msg) = msg else {
                    return Err(zbus::Error::Failure("system bus closed".into()));
                };
                reload = apply_signal(&mut engine, &msg?);
            }
            Some(done) = engine.ops.next(), if !engine.ops.is_empty() => engine.settle(done),
            cmd = rx.recv() => match cmd {
                Some(Cmd::SetEnabled(on)) => engine.set_enabled(on),
                Some(Cmd::ToggleDevice(address)) => engine.toggle_device(&address),
                None => return Ok(()),
            },
        }
    }
}

/// Runs sessions until the service is dropped, backing off while the bus is
/// gone.
pub(super) async fn run(mut rx: mpsc::UnboundedReceiver<Cmd>, published: Arc<Published>) {
    let mut backoff = Duration::from_secs(1);
    loop {
        match session(&mut rx, &published).await {
            Ok(()) => return,
            Err(e) => tracing::warn!(%e, "bluetooth: system bus lost; retrying"),
        }
        published.publish(Model::default().view());
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(60));
        while let Ok(cmd) = rx.try_recv() {
            tracing::debug!(?cmd, "bluetooth: dropped while offline");
            published.resend(&["enabled", "devices"]);
        }
    }
}
