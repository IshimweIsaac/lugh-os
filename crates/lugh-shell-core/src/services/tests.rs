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
            "say" => Ok(Value::String(args::string(args, 0)?)),
            other => Err(CallError::UnknownMethod(other.to_owned())),
        }
    }
}

#[test]
fn dispatch_snapshot_and_json() {
    let core = ShellCore::with_services(vec![Box::new(Echo), Box::new(StubService("network"))]);
    assert_eq!(core.snapshot()["echo"]["ready"], true);
    assert_eq!(
        core.call("echo.say", &[Value::from("hi")]),
        Ok(Value::from("hi"))
    );
    assert!(matches!(
        core.call("nope.x", &[]),
        Err(CallError::UnknownService(_))
    ));
    assert!(matches!(
        core.call("echo.say", &[]),
        Err(CallError::BadArgs(_))
    ));
    let reply: Value =
        serde_json::from_str(&core.handle_json(r#"{"id":7,"m":"echo.say","a":["yo"]}"#))
            .unwrap_or_default();
    assert_eq!(reply, serde_json::json!({ "id": 7, "r": "yo" }));
    let reply: Value = serde_json::from_str(&core.handle_json("{")).unwrap_or_default();
    assert!(reply["e"].is_string());
}

#[test]
fn sink_patch_and_wire_form() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let s2 = Arc::clone(&seen);
    let sink = Sink::new(move |e| {
        if let Ok(mut v) = s2.lock() {
            v.push(e.to_json());
        }
    });
    sink.patch("audio", serde_json::json!({ "volume": 0.5 }));
    sink.patch("audio", serde_json::json!({}));
    sink.signal("session", "unlocked", vec![]);
    let seen = seen.lock().map(|v| v.clone()).unwrap_or_default();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0],
        serde_json::json!({ "t": "patch", "s": "audio", "d": { "volume": 0.5 } })
    );
    assert_eq!(seen[1]["n"], "unlocked");
}
