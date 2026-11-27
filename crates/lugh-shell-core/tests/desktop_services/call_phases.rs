//! End-to-end phases about the services' calls.

use std::time::Duration;

use lugh_shell_core::services::CallError;
use serde_json::{Value, json};

use crate::common::{World, client, row, row_ws, workspace};

const FOCUS_B2: &str = r#"dispatch hl.dsp.focus({ window = "address:0xb2" })"#;
const RAISE_B2: &str =
    r#"dispatch hl.dsp.window.alter_zorder({ mode = "top", window = "address:0xb2" })"#;

pub(crate) fn wm_and_apps_calls(w: &World) {
    let (rig, fake) = (&w.rig, &w.fake);
    fake.take_requests();
    assert_eq!(rig.call("wm.switchWorkspace", json!([3])), Ok(Value::Null));
    assert_eq!(
        fake.requests(1),
        ["dispatch hl.dsp.focus({ workspace = 3 })"]
    );
    assert!(matches!(
        rig.call("wm.switchWorkspace", json!([-98])),
        Err(CallError::BadArgs(_))
    ));
    assert_eq!(rig.call("wm.activate", json!(["0xb2"])), Ok(Value::Null));
    assert_eq!(fake.requests(2), [FOCUS_B2, RAISE_B2]);
    assert!(matches!(
        rig.call("wm.activate", json!(["0xdead"])),
        Err(CallError::Failed(_))
    ));
    assert_eq!(
        rig.call("wm.moveToWorkspace", json!(["0xb2", 2])),
        Ok(Value::Null)
    );
    assert_eq!(
        fake.requests(1),
        [
            r#"dispatch hl.dsp.window.move({ workspace = 2, follow = false, window = "address:0xb2" })"#
        ]
    );
    assert!(matches!(
        rig.call("wm.moveToWorkspace", json!(["0xb2", 0])),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        rig.call("wm.moveToWorkspace", json!(["0xdead", 2])),
        Err(CallError::Failed(_))
    ));
    // The app is running and not focused: focus its window, no launch.
    assert_eq!(
        rig.call("apps.activate", json!(["firefox"])),
        Ok(Value::Null)
    );
    assert_eq!(
        fake.requests(2)[0],
        r#"dispatch hl.dsp.focus({ window = "address:0xa1" })"#
    );
    assert_eq!(rig.call("apps.quit", json!(["vlc"])), Ok(Value::Null));
    assert_eq!(
        fake.requests(1),
        [r#"dispatch hl.dsp.window.close({ window = "address:0xc3" })"#]
    );
    assert!(matches!(
        rig.call("wm.nope", json!([])),
        Err(CallError::UnknownMethod(_))
    ));
}

/// Minimized windows stay listed and are restored on activate.
pub(crate) fn minimized_windows(w: &mut World) {
    w.rig.seen.clear();
    w.set_client(client(
        "0xb2",
        "foot",
        "building 59/59",
        (-99, "special:minimized"),
        [300, 200, 700, 400],
    ));
    w.fake.set(
        "j/workspaces",
        json!([
            workspace(1, "1", 2),
            workspace(2, "2", 0),
            workspace(-99, "special:minimized", 1)
        ]),
    );
    w.fake
        .send("createworkspacev2>>-99,special:minimized\nmovewindowv2>>b2,-99,special:minimized\n");
    let moved = w.rig.seen.wait("minimized window", |e| {
        e["s"] == "wm" && row_ws(&e["d"]["toplevels"], "0xb2") == Some(-99)
    });
    assert!(
        moved["d"].get("workspaces").is_none(),
        "special workspaces are not dots: {moved}"
    );
    std::thread::sleep(Duration::from_millis(300)); // let the resnapshot pass
    w.fake.take_requests();
    assert_eq!(w.rig.call("wm.activate", json!(["0xb2"])), Ok(Value::Null));
    assert_eq!(
        w.fake.requests(3),
        [
            r#"dispatch hl.dsp.window.move({ workspace = 1, follow = false, window = "address:0xb2" })"#,
            FOCUS_B2,
            RAISE_B2,
        ]
    );
}

pub(crate) fn launching(w: &mut World) {
    let seen = &w.rig.seen;
    seen.clear();
    assert_eq!(w.rig.call("apps.launch", json!(["quick"])), Ok(Value::Null));
    let dock = seen.patch("apps", "dock")["dock"].clone();
    assert_eq!(
        row(&dock, "appId", "quick"),
        &json!({ "appId": "quick", "name": "Quick", "icon": "quick", "pinned": false,
                 "running": false, "windows": 0, "launching": true, "attention": false })
    );
    // Starting an app counts as a use: it shows up in `recent`.
    assert_eq!(
        seen.patch("launcher", "recent")["recent"],
        json!([{ "appId": "quick", "name": "Quick", "icon": "quick" }])
    );
    // Its window appears: no longer launching, now running.
    seen.clear();
    w.set_client(client(
        "0xd4",
        "quick",
        "Quick",
        (1, "1"),
        [10, 10, 100, 100],
    ));
    w.fake.send("openwindow>>d4,1,quick,Quick\n");
    let seen = &w.rig.seen;
    let dock = seen.patch("apps", "dock")["dock"].clone();
    let q = row(&dock, "appId", "quick");
    assert_eq!(
        (&q["launching"], &q["running"]),
        (&json!(false), &json!(true))
    );

    // A command that does not exist: a plain-language signal, and the
    // launching state is taken back.
    seen.clear();
    assert_eq!(
        w.rig.call("apps.launch", json!(["broken"])),
        Ok(Value::Null)
    );
    assert_eq!(
        seen.wait("launchFailed", |e| e["t"] == "signal"),
        json!({ "t": "signal", "s": "apps", "n": "launchFailed",
                "a": ["broken", "Broken couldn't start: command not found"] })
    );
    seen.wait("launching cleared", |e| {
        e["s"] == "apps"
            && e["d"]["dock"]
                .as_array()
                .is_some_and(|d| d.iter().all(|r| r["appId"] != "broken"))
    });
    assert!(matches!(
        w.rig.call("apps.launch", json!(["nope"])),
        Err(CallError::Failed(_))
    ));
}

pub(crate) fn launcher_search(w: &World) {
    let (rig, fake) = (&w.rig, &w.fake);
    rig.seen.clear();
    assert_eq!(
        rig.call("launcher.search", json!(["fire"])),
        Ok(Value::Null)
    );
    // Synchronous: the patch is there when the call returns.
    let events = rig.seen.all();
    assert_eq!(events.len(), 1);
    let d = &events[0]["d"];
    assert_eq!(
        (&d["query"], &d["searching"]),
        (&json!("fire"), &json!(false))
    );
    assert_eq!(
        d["results"][0],
        json!({ "kind": "app", "group": "Apps", "title": "Firefox", "subtitle": "Web Browser",
                "icon": "firefox", "target": "firefox" })
    );
    // Open windows are searchable by title.
    rig.seen.clear();
    rig.call("launcher.search", json!(["bunny"])).unwrap();
    assert_eq!(
        rig.seen.all()[0]["d"]["results"],
        json!([{ "kind": "window", "group": "Open windows", "title": "Big Buck Bunny",
                 "subtitle": "Switch to window", "icon": "vlc", "target": "0xc3" }])
    );
    // Activating that row focuses the window.
    fake.take_requests();
    assert_eq!(rig.call("launcher.activate", json!([0])), Ok(Value::Null));
    assert_eq!(
        fake.requests(2)[0],
        r#"dispatch hl.dsp.focus({ window = "address:0xc3" })"#
    );
    assert!(matches!(
        rig.call("launcher.activate", json!([7])),
        Err(CallError::BadArgs(_))
    ));
    rig.seen.clear();
    rig.call("launcher.search", json!([""])).unwrap();
    assert_eq!(
        rig.seen.all()[0]["d"],
        json!({ "query": "", "results": [], "searching": false })
    );
}
