//! End-to-end phases about what the `wm` service publishes.

use std::time::Duration;

use serde_json::{Value, json};

use crate::common::{EventCmd, World, client, ids, row, row_title, workspace};

pub(crate) fn firefox() -> Value {
    client(
        "0xa1",
        "firefox",
        "Lugh — Mozilla Firefox",
        (1, "1"),
        [100, 60, 900, 700],
    )
}

pub(crate) fn start() -> World {
    let foot = client(
        "0xb2",
        "foot",
        "amara@lugh: ~",
        (1, "1"),
        [300, 200, 700, 400],
    );
    World::start(
        vec![firefox(), foot],
        json!([workspace(1, "1", 2), workspace(2, "2", 0)]),
        firefox(),
    )
}

pub(crate) fn first_state(w: &World) {
    let rig = &w.rig;
    let first = rig.seen.patch("wm", "available");
    assert_eq!(first["available"], true);
    assert_eq!(
        first["workspaces"],
        json!([
            { "wsId": 1, "name": "1", "occupied": true },
            { "wsId": 2, "name": "2", "occupied": false },
            { "wsId": 3, "name": "3", "occupied": false },
            { "wsId": 4, "name": "4", "occupied": false },
        ])
    );
    assert_eq!(first["focusedAppId"], "firefox");
    assert_eq!(first["focusedAppName"], "Firefox");
    assert_eq!(first["focusedTitle"], "Lugh — Mozilla Firefox");
    assert_eq!(
        first["toplevels"],
        json!([
            { "winId": "0xa1", "appId": "firefox", "title": "Lugh — Mozilla Firefox",
              "workspace": 1, "focused": true,
              "x": 100, "y": 60, "width": 900, "height": 700,
              "monitorWidth": 1920, "monitorHeight": 1080, "monitor": "eDP-1" },
            // The class `foot` is matched to its reverse-DNS desktop id.
            { "winId": "0xb2", "appId": "org.codeberg.dnkl.foot", "title": "amara@lugh: ~",
              "workspace": 1, "focused": false,
              "x": 300, "y": 200, "width": 700, "height": 400,
              "monitorWidth": 1920, "monitorHeight": 1080, "monitor": "eDP-1" },
        ])
    );
    assert_eq!(first["activeOutput"], "eDP-1");
    // activeWorkspace 1 and dockOverlapped false equal the defaults: not sent.
    assert!(first.get("activeWorkspace").is_none() && first.get("dockOverlapped").is_none());

    let dock = rig.seen.patch("apps", "dock")["dock"].clone();
    assert_eq!(
        dock,
        json!([
            { "appId": "firefox", "name": "Firefox", "icon": "firefox", "pinned": true,
              "running": true, "windows": 1, "launching": false, "attention": false },
            { "appId": "org.codeberg.dnkl.foot", "name": "Terminal",
              "icon": "org.codeberg.dnkl.foot", "pinned": true, "running": true, "windows": 1,
              "launching": false, "attention": false },
        ])
    );

    let state = rig.svc("wm").state();
    assert_eq!(state["activeWorkspace"], 1);
    assert_eq!(state["dockOverlapped"], false);
    assert_eq!(state["toplevels"], first["toplevels"]);
    let apps = rig.svc("apps").state();
    assert_eq!(apps["dock"], dock);
    // Visible apps only, sorted by name.
    assert_eq!(
        ids(&apps["installed"], "name"),
        ["Broken", "Firefox", "Quick", "Terminal", "VLC"]
    );
    assert_eq!(
        row(&apps["installed"], "appId", "firefox"),
        &json!({ "appId": "firefox", "name": "Firefox", "genericName": "Web Browser",
                 "icon": "firefox", "keywords": "internet web" })
    );
    assert_eq!(
        rig.svc("launcher").state(),
        json!({ "query": "", "searching": false, "results": [], "recent": [] })
    );
}

/// A window opens, reaching into the dock's strip.
pub(crate) fn window_opens(w: &mut World) {
    w.rig.seen.clear();
    let vlc = client(
        "0xc3",
        "vlc",
        "Big Buck Bunny",
        (1, "1"),
        [200, 500, 800, 560],
    );
    w.set_client(vlc.clone());
    w.fake.set(
        "j/workspaces",
        json!([workspace(1, "1", 3), workspace(2, "2", 0)]),
    );
    w.fake.set("j/activewindow", vlc);
    w.fake.send("openwindow>>c3,1,vlc,Big Buck Bunny\nactivewindow>>vlc,Big Buck Bunny\nactivewindowv2>>c3\n");
    let seen = &w.rig.seen;
    let dock = seen.patch("apps", "dock")["dock"].clone();
    assert_eq!(
        ids(&dock, "appId"),
        ["firefox", "org.codeberg.dnkl.foot", "vlc"]
    );
    assert_eq!(row(&dock, "appId", "vlc")["pinned"], false);
    let focus = seen.patch("wm", "focusedAppId");
    assert_eq!(focus["focusedAppName"], "VLC");
    assert_eq!(focus["toplevels"].as_array().unwrap().len(), 3);
    assert!(focus.get("workspaces").is_none(), "unchanged array resent");
    // Geometry arrives with the debounced resnapshot: no polling involved.
    // The new window's geometry roles come with it.
    let overlap = seen.patch("wm", "dockOverlapped");
    assert_eq!(overlap["dockOverlapped"], true);
    let vlc_row = row(&overlap["toplevels"], "winId", "0xc3");
    assert_eq!(
        [
            &vlc_row["x"],
            &vlc_row["y"],
            &vlc_row["width"],
            &vlc_row["height"]
        ],
        [200, 500, 800, 560]
    );
}

pub(crate) fn title_storm_is_coalesced(w: &World) {
    let seen = &w.rig.seen;
    seen.clear();
    for i in 0..60 {
        w.fake.send(&format!("windowtitlev2>>b2,building {i}/59\n"));
        std::thread::sleep(Duration::from_millis(3));
    }
    seen.wait("final title", |e| {
        e["s"] == "wm" && row_title(&e["d"]["toplevels"], "0xb2") == Some("building 59/59".into())
    });
    let title_patches = seen
        .all()
        .iter()
        .filter(|e| e["s"] == "wm" && !e["d"]["toplevels"].is_null())
        .count();
    assert!(
        (1..=6).contains(&title_patches),
        "60 title events in ~200 ms gave {title_patches} patches"
    );
    assert!(
        seen.all().iter().all(|e| e["s"] == "wm"),
        "titles must not touch the dock"
    );
}

pub(crate) fn urgency_is_dock_attention(w: &World) {
    w.rig.seen.clear();
    w.fake.send("urgent>>b2\n");
    let dock = w.rig.seen.patch("apps", "dock")["dock"].clone();
    assert_eq!(
        row(&dock, "appId", "org.codeberg.dnkl.foot")["attention"],
        true
    );
}

/// A second, scaled output takes the focus.
pub(crate) fn second_output(w: &mut World) {
    // HDMI-A-1: 3840×2160 at scale 2 (1920×1080 logical) right of eDP-1,
    // showing workspace 2 with one window. The focus event names an output
    // the shell has not seen yet: it resnapshots.
    w.rig.seen.clear();
    w.fake.set(
        "j/monitors",
        json!([
            { "id": 0, "name": "eDP-1", "description": "", "width": 1920, "height": 1080,
              "x": 0, "y": 0, "scale": 1.0, "transform": 0, "focused": false,
              "activeWorkspace": { "id": 1, "name": "1" } },
            { "id": 1, "name": "HDMI-A-1", "description": "", "width": 3840, "height": 2160,
              "x": 1920, "y": 0, "scale": 2.0, "transform": 0, "focused": true,
              "activeWorkspace": { "id": 2, "name": "2" } },
        ]),
    );
    w.set_client(client(
        "0xe5",
        "vlc",
        "Trailer",
        (2, "2"),
        [2020, 140, 1200, 800],
    ));
    w.fake.set(
        "j/workspaces",
        json!([
            workspace(1, "1", 3),
            { "id": 2, "name": "2", "monitor": "HDMI-A-1", "windows": 1 },
            workspace(-99, "special:minimized", 1)
        ]),
    );
    w.fake
        .set("j/activeworkspace", json!({ "id": 2, "name": "2" }));
    w.fake.send("focusedmon>>HDMI-A-1,2\n");
    let rig = &w.rig;
    let d = rig.seen.patch("wm", "activeOutput");
    assert_eq!(d["activeOutput"], "HDMI-A-1");
    let d = rig.seen.wait("window on HDMI-A-1", |e| {
        e["s"] == "wm"
            && e["d"]["toplevels"]
                .as_array()
                .is_some_and(|r| r.iter().any(|w| w["winId"] == "0xe5"))
    });
    let on_hdmi = row(&d["d"]["toplevels"], "winId", "0xe5");
    for (key, want) in [
        ("x", json!(100)),
        ("y", json!(140)),
        ("width", json!(1200)),
        ("height", json!(800)),
        ("monitorWidth", json!(1920)),
        ("monitorHeight", json!(1080)),
        ("monitor", json!("HDMI-A-1")),
    ] {
        assert_eq!(on_hdmi[key], want, "{key}");
    }
    assert_eq!(rig.svc("wm").state()["activeOutput"], "HDMI-A-1");
    // Back to the known laptop panel: straight from the event.
    rig.seen.clear();
    w.fake.send("focusedmon>>eDP-1,1\n");
    assert_eq!(
        rig.seen.patch("wm", "activeOutput")["activeOutput"],
        "eDP-1"
    );
}

/// The event socket drops: unavailable, then back.
pub(crate) fn socket_drop(w: &World) {
    let seen = &w.rig.seen;
    seen.clear();
    w.fake.events.send(EventCmd::Drop).unwrap();
    seen.wait("available:false", |e| {
        e["s"] == "wm" && e["d"]["available"] == false
    });
    seen.wait("available:true", |e| {
        e["s"] == "wm" && e["d"]["available"] == true
    });
    // Still alive afterwards.
    seen.clear();
    w.fake.send("windowtitlev2>>a1,Back online\n");
    let d = seen.patch("wm", "toplevels");
    assert_eq!(
        row_title(&d["toplevels"], "0xa1"),
        Some("Back online".into())
    );
}
