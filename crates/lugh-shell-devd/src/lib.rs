//! `lugh-shell-devd`: one [`ShellCore`] behind a WebSocket, for development.
//!
//! The QML preview (`backend/WsBackend.qml`) connects to it and drives the real
//! services of the dev machine. Protocol (`docs/specs/shell-bridge.md`):
//!
//! - every text frame from a client is a request
//!   `{"id":7,"m":"network.connectTo","a":[…]}` and gets one reply frame
//!   `{"id":7,"r":…}` / `{"id":7,"e":"msg"}` ([`ShellCore::handle_json`]);
//! - a request with `m == "core.snapshot"` is additionally answered with
//!   `{"t":"snapshot","d":{…}}`, to that client only;
//! - every core event is broadcast to all clients
//!   (`{"t":"patch",…}` / `{"t":"signal",…}`).
//!
//! Replies, snapshots and events share one bounded queue per client, so a
//! client sees them in order. A client whose queue overflows is dropped: the
//! core never waits for a socket.

use lugh_shell_core::services::ShellCore;
use serde_json::Value;

mod hub;
mod server;

pub use hub::{Hub, Registration};
pub use server::{origin_allowed, resolve_listen, serve};

/// Frames a client may have pending before it is dropped.
pub const DEFAULT_QUEUE: usize = 256;

/// Handles one request frame of client `id`: queues the reply and, for
/// `core.snapshot`, the snapshot event.
///
/// A snapshot must not be queued behind a patch that is newer than it (the
/// client would end on stale state), so it is retaken when a broadcast slipped
/// in between taking and queuing it.
pub fn handle_request(core: &ShellCore, hub: &Hub, id: u64, request: &str) {
    let wants_snapshot = serde_json::from_str::<Value>(request)
        .ok()
        .is_some_and(|v| v.get("m").and_then(Value::as_str) == Some("core.snapshot"));
    if !wants_snapshot {
        hub.send_to(id, vec![core.handle_json(request)], None);
        return;
    }
    const TRIES: u32 = 4;
    for attempt in 1..=TRIES {
        let seq = hub.seq();
        let reply = core.handle_json(request);
        let snapshot = serde_json::json!({ "t": "snapshot", "d": core.snapshot() }).to_string();
        let guard = (attempt < TRIES).then_some(seq);
        if hub.send_to(id, vec![reply, snapshot], guard) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use std::sync::Arc;
    use std::time::Duration;

    use lugh_shell_core::services::{CallError, Service, StubService};

    use super::*;

    #[derive(Debug)]
    struct Echo;
    impl Service for Echo {
        fn name(&self) -> &'static str {
            "echo"
        }
        fn state(&self) -> Value {
            serde_json::json!({ "ready": true })
        }
        fn call(&self, method: &str, args: &[Value]) -> Result<Value, CallError> {
            match method {
                "say" => Ok(args.first().cloned().unwrap_or(Value::Null)),
                other => Err(CallError::UnknownMethod(other.to_owned())),
            }
        }
    }

    fn core() -> ShellCore {
        ShellCore::with_services(vec![Box::new(Echo), Box::new(StubService("network"))])
    }

    fn next(reg: &mut Registration) -> Value {
        serde_json::from_str(reg.queue.try_recv().unwrap().as_str()).unwrap()
    }

    #[test]
    fn request_gets_one_reply() {
        let (core, hub) = (core(), Hub::new(8));
        let mut a = hub.register();
        let mut b = hub.register();
        handle_request(&core, &hub, a.id, r#"{"id":1,"m":"echo.say","a":["hi"]}"#);
        assert_eq!(next(&mut a), serde_json::json!({ "id": 1, "r": "hi" }));
        assert!(a.queue.try_recv().is_err());
        assert!(b.queue.try_recv().is_err(), "replies go to the caller only");

        handle_request(&core, &hub, a.id, r#"{"id":2,"m":"network.scan"}"#);
        assert!(next(&mut a)["e"].is_string());
        handle_request(&core, &hub, a.id, "not json");
        assert!(next(&mut a)["e"].is_string());
    }

    #[test]
    fn snapshot_request_gets_reply_then_snapshot_event() {
        let (core, hub) = (core(), Hub::new(8));
        let mut a = hub.register();
        handle_request(&core, &hub, a.id, r#"{"id":3,"m":"core.snapshot","a":[]}"#);
        let reply = next(&mut a);
        assert_eq!(reply["id"], 3);
        assert_eq!(reply["r"]["echo"]["ready"], true);
        let snap = next(&mut a);
        assert_eq!(snap["t"], "snapshot");
        assert_eq!(
            snap["d"],
            serde_json::json!({ "echo": { "ready": true }, "network": {} })
        );
        assert!(a.queue.try_recv().is_err());
    }

    #[test]
    fn events_reach_every_client_in_order() {
        let hub = Arc::new(Hub::new(8));
        let sink = hub.sink(false);
        let mut a = hub.register();
        let mut b = hub.register();
        sink.patch("audio", serde_json::json!({ "volume": 0.5 }));
        sink.signal("session", "unlocked", vec![]);
        for reg in [&mut a, &mut b] {
            assert_eq!(
                next(reg),
                serde_json::json!({ "t": "patch", "s": "audio", "d": { "volume": 0.5 } })
            );
            assert_eq!(next(reg)["n"], "unlocked");
        }
        assert_eq!(hub.seq(), 2);
    }

    #[test]
    fn slow_client_is_dropped_and_others_keep_going() {
        let hub = Hub::new(2);
        let slow = hub.register();
        let mut ok = hub.register();
        for i in 0..5 {
            hub.broadcast(format!("{i}"));
            let _ = ok.queue.try_recv().unwrap();
        }
        assert_eq!(hub.client_count(), 1);
        // The kill permit is stored, so the connection task sees it.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), slow.kill.notified())
                .await
                .unwrap();
        });
        // Replies overflow the same way.
        let core = core();
        let lazy = hub.register();
        for _ in 0..3 {
            handle_request(&core, &hub, lazy.id, r#"{"m":"echo.say","a":[1]}"#);
        }
        assert_eq!(hub.client_count(), 1);
        hub.unregister(ok.id);
        assert_eq!(hub.client_count(), 0);
    }

    #[test]
    fn stale_snapshot_is_not_queued() {
        let hub = Hub::new(8);
        let mut a = hub.register();
        let seq = hub.seq();
        hub.broadcast("{\"t\":\"patch\"}");
        assert!(!hub.send_to(a.id, vec!["snap".to_owned()], Some(seq)));
        assert!(hub.send_to(a.id, vec!["snap".to_owned()], Some(hub.seq())));
        assert_eq!(a.queue.try_recv().unwrap().as_str(), "{\"t\":\"patch\"}");
        assert_eq!(a.queue.try_recv().unwrap().as_str(), "snap");
    }
}
