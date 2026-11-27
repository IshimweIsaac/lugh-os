//! End-to-end tests of the `wm`, `apps` and `launcher` services against a
//! fake Hyprland (request + event sockets in a temporary directory), a
//! temporary app directory and no systemd.

#![allow(clippy::unwrap_used)]

mod call_phases;
mod common;
mod wm_phases;

use std::time::Duration;

use lugh_shell_core::services::CallError;
use serde_json::{Value, json};

use common::{Rig, ids, write_app};

/// One session, phase after phase: each phase starts from the state the
/// previous one left.
#[test]
fn wm_apps_and_launcher_end_to_end() {
    let mut w = wm_phases::start();
    wm_phases::first_state(&w);
    wm_phases::window_opens(&mut w);
    wm_phases::title_storm_is_coalesced(&w);
    wm_phases::urgency_is_dock_attention(&w);
    call_phases::wm_and_apps_calls(&w);
    call_phases::minimized_windows(&mut w);
    call_phases::launching(&mut w);
    call_phases::launcher_search(&w);
    wm_phases::second_output(&mut w);
    wm_phases::socket_drop(&w);
}

#[test]
fn without_a_compositor_everything_still_answers() {
    let rig = Rig::start(None);
    assert_eq!(
        rig.svc("wm").state(),
        json!({ "available": false, "workspaces": [], "activeWorkspace": 1,
                "focusedAppId": "", "focusedAppName": "", "focusedTitle": "",
                "toplevels": [], "dockOverlapped": false, "activeOutput": "" })
    );
    // Pinned and installed apps only; nothing runs.
    let apps = rig.svc("apps").state();
    assert_eq!(
        ids(&apps["dock"], "appId"),
        ["firefox", "org.codeberg.dnkl.foot"]
    );
    assert!(
        apps["dock"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["running"] == false && d["windows"] == 0)
    );
    assert!(matches!(
        rig.call("wm.switchWorkspace", json!([2])),
        Err(CallError::Failed(_))
    ));
    assert_eq!(rig.call("apps.quit", json!(["firefox"])), Ok(Value::Null));
    assert_eq!(rig.call("apps.rescan", json!([])), Ok(Value::Null));
    rig.call("launcher.search", json!(["term"])).unwrap();
    let d = rig.seen.patch("launcher", "results");
    assert_eq!(d["results"][0]["target"], "org.codeberg.dnkl.foot");
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        rig.seen.all().iter().all(|e| e["s"] != "wm"),
        "no wm events without a compositor"
    );
}

#[test]
fn rescan_picks_up_a_new_app() {
    let rig = Rig::start(None);
    let dir = rig.apps.path().join("applications");
    // Directory mtimes have one-second granularity on some filesystems.
    std::thread::sleep(Duration::from_millis(1100));
    write_app(&dir, "aaa-new", "Aardvark", "/bin/true", "");
    assert_eq!(rig.call("apps.rescan", json!([])), Ok(Value::Null));
    let installed = rig.seen.patch("apps", "installed")["installed"].clone();
    assert_eq!(installed[0]["appId"], "aaa-new");
    // Nothing changed since: a second rescan is silent.
    rig.seen.clear();
    assert_eq!(rig.call("apps.rescan", json!([])), Ok(Value::Null));
    std::thread::sleep(Duration::from_millis(200));
    assert!(rig.seen.all().is_empty());
}
