//! The connected clients and their bounded outgoing queues.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use lugh_shell_core::services::{Event, Sink};
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Utf8Bytes;

/// What a connection task gets from [`Hub::register`].
#[derive(Debug)]
pub struct Registration {
    /// Client id, for [`Hub::send_to`] and [`Hub::unregister`].
    pub id: u64,
    /// Frames to write to this client, in order.
    pub queue: mpsc::Receiver<Utf8Bytes>,
    /// Notified when the hub drops the client (overflow or shutdown).
    pub kill: Arc<Notify>,
}

#[derive(Debug)]
struct Client {
    tx: mpsc::Sender<Utf8Bytes>,
    kill: Arc<Notify>,
}

#[derive(Debug, Default)]
struct HubInner {
    next_id: u64,
    /// Number of broadcasts so far (see [`crate::handle_request`]).
    seq: u64,
    clients: HashMap<u64, Client>,
}

/// The connected clients and their outgoing queues. Nothing here blocks or
/// awaits, so [`Hub::broadcast`] is safe to call from the core's [`Sink`].
#[derive(Debug)]
pub struct Hub {
    capacity: usize,
    inner: Mutex<HubInner>,
}

impl Hub {
    /// A hub whose clients may each have `capacity` frames pending.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            inner: Mutex::new(HubInner::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HubInner> {
        match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// A [`Sink`] that broadcasts every core event; with `print`, each event is
    /// logged too.
    #[must_use]
    pub fn sink(self: &Arc<Self>, print: bool) -> Sink {
        let hub = Arc::clone(self);
        Sink::new(move |event: Event| {
            let text = event.to_json().to_string();
            if print {
                tracing::info!(target: "event", "{text}");
            }
            hub.broadcast(text);
        })
    }

    /// Adds a client.
    #[must_use]
    pub fn register(&self) -> Registration {
        let (tx, queue) = mpsc::channel(self.capacity);
        let kill = Arc::new(Notify::new());
        let mut inner = self.lock();
        inner.next_id += 1;
        let id = inner.next_id;
        inner.clients.insert(
            id,
            Client {
                tx,
                kill: Arc::clone(&kill),
            },
        );
        Registration { id, queue, kill }
    }

    /// Forgets a client (no-op when it is already gone).
    pub fn unregister(&self, id: u64) {
        self.lock().clients.remove(&id);
    }

    /// Number of connected clients.
    #[must_use]
    pub fn client_count(&self) -> usize {
        self.lock().clients.len()
    }

    fn drop_client(inner: &mut HubInner, id: u64, why: &str) {
        if let Some(c) = inner.clients.remove(&id) {
            tracing::warn!(client = id, "{why}; dropping the client");
            c.kill.notify_one();
        }
    }

    /// Queues `text` for every client. Clients that cannot take it are dropped.
    pub fn broadcast(&self, text: impl Into<Utf8Bytes>) {
        let text = text.into();
        let mut inner = self.lock();
        inner.seq += 1;
        let full: Vec<u64> = inner
            .clients
            .iter()
            .filter(|(_, c)| c.tx.try_send(text.clone()).is_err())
            .map(|(id, _)| *id)
            .collect();
        for id in full {
            Self::drop_client(&mut inner, id, "client is too slow (queue full)");
        }
    }

    /// Queues `frames` for one client, which is dropped when it cannot take
    /// them. With `if_seq`, nothing is queued and `false` is returned when a
    /// broadcast happened since that [`Hub::seq`] value.
    pub fn send_to(&self, id: u64, frames: Vec<String>, if_seq: Option<u64>) -> bool {
        let mut inner = self.lock();
        if if_seq.is_some_and(|s| s != inner.seq) {
            return false;
        }
        let Some(client) = inner.clients.get(&id) else {
            return true;
        };
        let overflow = frames
            .into_iter()
            .any(|f| client.tx.try_send(f.into()).is_err());
        if overflow {
            Self::drop_client(&mut inner, id, "client is too slow (queue full)");
        }
        true
    }

    /// Broadcast counter.
    #[must_use]
    pub fn seq(&self) -> u64 {
        self.lock().seq
    }

    /// Drops every client (shutdown).
    pub fn close_all(&self) {
        let mut inner = self.lock();
        for (_, c) in inner.clients.drain() {
            c.kill.notify_one();
        }
    }
}
