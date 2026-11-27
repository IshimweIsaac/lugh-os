//! `Services.bluetooth` — BlueZ over the system bus.
//!
//! State: `available` (an adapter exists), `enabled` (`Adapter1.Powered`),
//! `devices` (paired or connected only; connected first, then by name) with
//! roles `address`, `name`, `icon` (Lucide), `paired`, `connected`, `battery`
//! (−1 unknown), `busy`. Methods: `setEnabled(on)`, `toggleDevice(address)`.
//!
//! Signal-driven (`InterfacesAdded/Removed`, `PropertiesChanged`,
//! `NameOwnerChanged`); BlueZ absent or restarting is `available: false`.

mod bluez;
mod model;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use serde_json::Value;
use tokio::sync::mpsc;

use self::model::Model;
use super::power::bus::Published;
use super::{CallError, Context, Service, args};

const NAME: &str = "bluetooth";
const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
/// How long a connect/disconnect may take before `busy` is cleared.
const OP_TIMEOUT: Duration = Duration::from_secs(20);

type OpResult = Result<(), String>;

/// The things we ask BlueZ to do.
trait BtIo {
    fn set_powered(&self, adapter: &str, on: bool) -> BoxFuture<'static, OpResult>;
    /// `Device1.Connect` (`connect`) or `Device1.Disconnect`.
    fn set_connected(&self, device: &str, connect: bool) -> BoxFuture<'static, OpResult>;
}

/// An operation that settled.
#[derive(Debug)]
enum Done {
    Powered(OpResult),
    Device(String, OpResult),
}

/// `op`, failed after `timeout`.
async fn timed(timeout: Duration, op: impl Future<Output = OpResult>) -> OpResult {
    tokio::time::timeout(timeout, op)
        .await
        .unwrap_or_else(|_| Err("timed out".into()))
}

struct Engine<I> {
    io: I,
    model: Model,
    ops: FuturesUnordered<BoxFuture<'static, Done>>,
    published: Arc<Published>,
    timeout: Duration,
}

impl<I> std::fmt::Debug for Engine<I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("model", &self.model)
            .field("ops", &self.ops.len())
            .finish_non_exhaustive()
    }
}

impl<I: BtIo> Engine<I> {
    fn new(io: I, published: Arc<Published>) -> Self {
        Self {
            io,
            model: Model::default(),
            ops: FuturesUnordered::new(),
            published,
            timeout: OP_TIMEOUT,
        }
    }

    fn publish(&self) {
        self.published.publish(self.model.view());
    }

    /// BlueZ went away (or is about to be re-read from scratch).
    fn reset(&mut self) {
        self.model = Model::default();
        self.ops.clear();
        self.publish();
    }

    fn set_enabled(&mut self, on: bool) {
        let Some(adapter) = self.model.adapter() else {
            tracing::debug!("bluetooth.setEnabled: no adapter");
            self.published.resend(&["enabled", "devices"]);
            return;
        };
        let op = timed(self.timeout, self.io.set_powered(adapter, on));
        self.ops.push(op.map(Done::Powered).boxed());
    }

    fn toggle_device(&mut self, address: &str) {
        let Some((path, device)) = self.model.device_by_address(address) else {
            tracing::debug!(address, "bluetooth.toggleDevice: unknown device");
            return;
        };
        if self.model.busy.contains(address) {
            return;
        }
        let op = timed(self.timeout, self.io.set_connected(path, !device.connected));
        let addr = address.to_owned();
        self.ops.push(op.map(|r| Done::Device(addr, r)).boxed());
        self.model.busy.insert(address.to_owned());
        self.publish();
    }

    fn settle(&mut self, done: Done) {
        match done {
            Done::Powered(Ok(())) => {}
            Done::Powered(Err(e)) => {
                tracing::warn!(%e, "could not switch the Bluetooth adapter");
                // The UI switched optimistically: put it back.
                self.published.resend(&["enabled", "devices"]);
            }
            Done::Device(address, result) => {
                if let Err(e) = result {
                    tracing::warn!(address, %e, "Bluetooth connect/disconnect failed");
                }
                self.model.busy.remove(&address);
                self.publish();
            }
        }
    }
}

#[derive(Debug)]
enum Cmd {
    SetEnabled(bool),
    ToggleDevice(String),
}

#[derive(Debug)]
struct Bluetooth {
    published: Arc<Published>,
    tx: mpsc::UnboundedSender<Cmd>,
}

impl Service for Bluetooth {
    fn name(&self) -> &'static str {
        NAME
    }
    fn state(&self) -> Value {
        self.published.state()
    }
    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        let cmd = match method {
            "setEnabled" => Cmd::SetEnabled(args::bool(a, 0)?),
            "toggleDevice" => Cmd::ToggleDevice(args::string(a, 0)?),
            other => return Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        };
        self.tx
            .send(cmd)
            .map_err(|_| CallError::Failed("bluetooth service stopped".into()))?;
        Ok(Value::Null)
    }
}

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let published = Arc::new(Published::new(
        NAME,
        ctx.sink.clone(),
        Model::default().view(),
    ));
    let (tx, rx) = mpsc::unbounded_channel();
    ctx.runtime.spawn(bluez::run(rx, Arc::clone(&published)));
    Box::new(Bluetooth { published, tx })
}
