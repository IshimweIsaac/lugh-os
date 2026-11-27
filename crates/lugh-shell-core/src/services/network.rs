//! `Services.network` — Wi-Fi and connectivity through NetworkManager.
//!
//! Three layers:
//! - [`model`]: the pure state machine and the patch publisher (unit-tested,
//!   no I/O);
//! - [`nm`]: NetworkManager and BlueZ over the system bus, signal-driven;
//! - this file: the [`Service`] and the small driver task that connects them.
//!
//! Nothing polls. The driver sleeps until a D-Bus signal, a UI call or one of
//! its own one-shot timers (scan 10 s, connect 30 s, strength flush ≤ 2 s)
//! arrives. When NetworkManager is missing or restarts, the state says
//! `wifiAvailable: false` / `connected: false` and recovers by itself.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde_json::Value;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::{CallError, Context, Event, Service, Sink, args};

mod model;
mod nm;
#[cfg(test)]
mod tests;

use model::{Command, Effect, Input, Machine, Publisher, Request};

const NAME: &str = "network";

/// Executes [`Request`]s against the system. The answer is what the machine
/// must hear about it (often nothing: NetworkManager's signals tell the rest).
trait Backend: Send + Sync + 'static {
    fn run(&self, req: Request) -> impl Future<Output = Vec<Input>> + Send;
}

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let backend = Arc::new(nm::Nm::default());
    let service = NetworkService::spawn(&ctx.runtime, ctx.sink.clone(), Arc::clone(&backend));
    ctx.runtime.spawn(nm::watch(backend, service.tx.clone()));
    Box::new(service)
}

#[derive(Debug)]
struct NetworkService {
    tx: UnboundedSender<Input>,
    publisher: Arc<Mutex<Publisher>>,
}

fn lock(p: &Mutex<Publisher>) -> MutexGuard<'_, Publisher> {
    p.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl NetworkService {
    fn spawn<B: Backend>(runtime: &tokio::runtime::Handle, sink: Sink, backend: Arc<B>) -> Self {
        let (tx, rx) = unbounded_channel();
        let publisher = Arc::new(Mutex::new(Publisher::default()));
        // Requests run one at a time, in order (off then on stays off-on).
        let (req_tx, req_rx) = unbounded_channel();
        runtime.spawn(run_requests(backend, req_rx, tx.clone()));
        runtime.spawn(drive(rx, tx.clone(), req_tx, Arc::clone(&publisher), sink));
        Self { tx, publisher }
    }
}

impl Service for NetworkService {
    fn name(&self) -> &'static str {
        NAME
    }

    fn state(&self) -> Value {
        lock(&self.publisher).published().to_json()
    }

    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        let command = match method {
            "setWifiEnabled" => Command::SetWifiEnabled(args::bool(a, 0)?),
            "setAirplaneMode" => Command::SetAirplaneMode(args::bool(a, 0)?),
            "rescan" => Command::Rescan,
            "connectTo" => Command::Connect {
                ssid: args::string(a, 0)?,
                password: args::string_or_empty(a, 1),
            },
            "disconnect" => Command::Disconnect,
            other => return Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        };
        self.tx
            .send(Input::Command(command))
            .map_err(|_| CallError::Failed("network service stopped".to_owned()))?;
        Ok(Value::Null)
    }
}

async fn run_requests<B: Backend>(
    backend: Arc<B>,
    mut requests: UnboundedReceiver<Request>,
    tx: UnboundedSender<Input>,
) {
    while let Some(req) = requests.recv().await {
        for input in backend.run(req).await {
            if tx.send(input).is_err() {
                return;
            }
        }
    }
}

/// The one task that owns the machine: applies inputs, starts effects and
/// publishes what changed.
async fn drive(
    mut rx: UnboundedReceiver<Input>,
    tx: UnboundedSender<Input>,
    requests: UnboundedSender<Request>,
    publisher: Arc<Mutex<Publisher>>,
    sink: Sink,
) {
    let mut machine = Machine::default();
    // When a held-back strength patch is due.
    let mut flush: Option<tokio::time::Instant> = None;
    loop {
        let mut next = tokio::select! {
            input = rx.recv() => match input {
                Some(input) => Some(input),
                None => return,
            },
            () = async {
                match flush {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            } => None,
        };
        let mut force: Vec<&str> = Vec::new();
        // Bursts (a scan's worth of access points) become one patch.
        while let Some(input) = next {
            for effect in machine.handle(input) {
                match effect {
                    Effect::Io(req) => {
                        let _ = requests.send(req);
                    }
                    Effect::Timer(kind, id, after) => {
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            tokio::time::sleep(after).await;
                            let _ = tx.send(Input::Timeout(kind, id));
                        });
                    }
                    Effect::Republish(keys) => force.extend(keys),
                }
            }
            next = rx.try_recv().ok();
        }
        let (patch, wait) = lock(&publisher).update(machine.view(), Instant::now(), &force);
        flush = wait.map(|w| tokio::time::Instant::now() + w);
        if let Some(data) = patch {
            sink.send(Event::Patch {
                service: NAME,
                data,
            });
        }
    }
}
