use super::*;
use crate::services::{Event, Sink};
use std::sync::RwLock;

fn local_service() -> (
    Notifications,
    Arc<Mutex<Vec<Event>>>,
    tokio::runtime::Runtime,
) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap_or_else(|e| panic!("runtime: {e}"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = Arc::clone(&seen);
    let ctx = Context {
        sink: Sink::new(move |e| {
            if let Ok(mut v) = s2.lock() {
                v.push(e);
            }
        }),
        runtime: rt.handle().clone(),
        config: Arc::new(RwLock::new(crate::config::DesktopConfig::default())),
    };
    // No bus task: the receiver is dropped, sends are ignored.
    let (bus, _rx) = mpsc::unbounded_channel();
    let inner = Arc::new(Inner {
        ctx,
        store: Mutex::new(Store::new(false)),
        bus,
    });
    (Notifications { inner }, seen, rt)
}

fn drain(seen: &Arc<Mutex<Vec<Event>>>) -> Vec<Value> {
    seen.lock()
        .map(|mut v| v.drain(..).map(|e| e.to_json()).collect())
        .unwrap_or_default()
}

#[test]
fn local_notify_patches_only_changed_keys() {
    let (svc, seen, _rt) = local_service();
    let id = svc.call(
        "notify",
        &[
            json!("Lugh Store"),
            json!("Updates ready"),
            json!("12 updates"),
            json!(0),
            json!([{ "key": "install", "label": "Install now" }]),
            json!("/tmp/a b.png"),
        ],
    );
    assert_eq!(id, Ok(json!(1)));
    let ev = drain(&seen);
    assert_eq!(ev.len(), 1);
    let row = &ev[0]["d"]["popups"][0];
    assert_eq!(row["appIcon"], "lugh store");
    assert_eq!(row["urgency"], 0);
    assert_eq!(row["image"], "file:///tmp/a%20b.png");
    assert_eq!(
        row["actions"],
        "[{\"key\":\"install\",\"label\":\"Install now\"}]"
    );
    assert_eq!(ev[0]["d"]["history"][0]["nid"], 1);
    assert!(ev[0]["d"].get("dnd").is_none());

    // Actions as a JSON string, icon override, default urgency.
    let _ = svc.call(
        "notify",
        &[
            json!("Files"),
            json!("Copied"),
            Value::Null,
            Value::Null,
            json!("[{\"key\":\"default\",\"label\":\"Open\"}]"),
            json!(""),
            json!("folder"),
        ],
    );
    let ev = drain(&seen);
    let row = &ev[0]["d"]["popups"][0];
    assert_eq!(
        (&row["appIcon"], &row["urgency"]),
        (&json!("folder"), &json!(1))
    );
    assert_eq!(row["actions"], "[{\"key\":\"default\",\"label\":\"Open\"}]");

    assert_eq!(svc.call("expire", &[json!(1)]), Ok(Value::Null));
    let ev = drain(&seen);
    assert_eq!(ev.len(), 1);
    assert!(ev[0]["d"].get("history").is_none(), "only popups changed");
    assert_eq!(ev[0]["d"]["popups"].as_array().map(Vec::len), Some(1));

    assert_eq!(svc.call("expire", &[json!(1)]), Ok(Value::Null));
    assert!(drain(&seen).is_empty(), "no change, no patch");

    assert_eq!(svc.state()["history"].as_array().map(Vec::len), Some(2));
    assert_eq!(svc.state()["dnd"], false);
}

#[test]
fn invoke_action_signals_then_dismisses() {
    let (svc, seen, _rt) = local_service();
    let _ = svc.call("notify", &[json!("App"), json!("Hi")]);
    drain(&seen);
    assert_eq!(
        svc.call("invokeAction", &[json!(1.0), json!("default")]),
        Ok(Value::Null)
    );
    let ev = drain(&seen);
    assert_eq!(ev.len(), 2);
    assert_eq!(
        ev[0],
        json!({ "t": "signal", "s": "notifications", "n": "actionInvoked", "a": [1, "default"] })
    );
    assert_eq!(ev[1]["d"], json!({ "popups": [], "history": [] }));
    // Gone: a second invoke does nothing.
    let _ = svc.call("invokeAction", &[json!(1), json!("default")]);
    assert!(drain(&seen).is_empty());

    let _ = svc.call("notify", &[json!("App"), json!("Hi")]);
    let _ = svc.call("clearAll", &[]);
    assert_eq!(svc.state()["history"], json!([]));
    assert!(matches!(
        svc.call("dismiss", &[json!(-1)]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("nope", &[]),
        Err(CallError::UnknownMethod(_))
    ));
}
