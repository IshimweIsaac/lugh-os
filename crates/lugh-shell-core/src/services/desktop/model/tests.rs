//! Unit tests of the pure desktop cores.

use super::*;
use crate::launcher::Locale;

fn entry(id: &str, wm_class: Option<&str>) -> DesktopEntry {
    let mut text = format!("[Desktop Entry]\nType=Application\nName={id}\nExec={id}\n");
    if let Some(c) = wm_class {
        text.push_str(&format!("StartupWMClass={c}\n"));
    }
    DesktopEntry::parse(&text, id, &Locale::untranslated()).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn matcher_real_world_cases() {
    let entries = vec![
        entry("firefox-esr", Some("firefox-esr")),
        entry("org.mozilla.firefox", None),
        entry("org.codeberg.dnkl.foot", None),
        entry("org.codeberg.dnkl.footclient", None),
        entry("org.codeberg.dnkl.foot-server", None),
        entry("code-oss", Some("code-oss")),
        entry("code", Some("Code")),
        entry("google-chrome", Some("Google-chrome")),
        entry("idea", Some("jetbrains-idea")),
        entry("org.kde.dolphin", None),
        entry("vlc", None),
        entry("libreoffice-writer", Some("libreoffice-writer")),
        entry("org.telegram.desktop", None),
        entry("Alacritty", None),
    ];
    let m = |class: &str| match_app(&entries, class);
    // Exact id.
    assert_eq!(m("firefox-esr"), Some("firefox-esr"));
    assert_eq!(m("org.kde.dolphin"), Some("org.kde.dolphin"));
    assert_eq!(m("code-oss"), Some("code-oss"));
    assert_eq!(m("org.codeberg.dnkl.foot"), Some("org.codeberg.dnkl.foot"));
    // Last id segment (reverse-DNS ids, Flatpak).
    assert_eq!(m("firefox"), Some("org.mozilla.firefox"));
    assert_eq!(m("foot"), Some("org.codeberg.dnkl.foot"));
    assert_eq!(m("footclient"), Some("org.codeberg.dnkl.footclient"));
    assert_eq!(m("dolphin"), Some("org.kde.dolphin"));
    // StartupWMClass, exact and case-insensitive.
    assert_eq!(m("Google-chrome"), Some("google-chrome"));
    assert_eq!(m("google-chrome"), Some("google-chrome"));
    assert_eq!(m("jetbrains-idea"), Some("idea"));
    assert_eq!(m("Code"), Some("code"));
    // Case-insensitive id.
    assert_eq!(m("VLC"), Some("vlc"));
    assert_eq!(m("alacritty"), Some("Alacritty"));
    // Unknown, empty, and segments that must not match.
    assert_eq!(m("steam_app_440"), None);
    assert_eq!(m(""), None);
    assert_eq!(m("fire"), None);
    assert_eq!(m("server"), None);
}

#[test]
fn matcher_reverse_dns_class_and_precedence() {
    let entries = vec![
        entry("firefox-beta", Some("firefox")),
        entry("firefox", None),
        entry("thunderbird", None),
    ];
    // The exact id wins over another entry's StartupWMClass.
    assert_eq!(match_app(&entries, "firefox"), Some("firefox"));
    // A Flatpak-style class finds the distro entry.
    assert_eq!(match_app(&entries, "org.mozilla.firefox"), Some("firefox"));
    assert_eq!(
        match_app(&entries, "org.mozilla.Thunderbird"),
        Some("thunderbird")
    );
}

fn info(id: &str) -> Option<(String, String)> {
    match id {
        "firefox" => Some(("Firefox".into(), "firefox".into())),
        "files" => Some(("Files".into(), "system-file-manager".into())),
        "vlc" => Some(("VLC".into(), "vlc".into())),
        "foot" => Some(("Terminal".into(), "utilities-terminal".into())),
        _ => None,
    }
}

fn running(id: &str, windows: u32, urgent: bool) -> AppWindows {
    AppWindows {
        app_id: id.into(),
        windows,
        urgent,
    }
}

#[test]
fn dock_pinned_then_running_then_launching() {
    let pinned: Vec<String> = ["firefox", "not-installed", "files", "firefox"]
        .map(String::from)
        .to_vec();
    let run = [
        running("vlc", 1, true),
        running("firefox", 2, false),
        running("mystery", 1, false),
        running("", 1, false),
    ];
    let dock = build_dock(&pinned, &run, &["files", "foot", "ghost"], info);
    let ids: Vec<&str> = dock.iter().map(|d| d.app_id.as_str()).collect();
    assert_eq!(ids, ["firefox", "files", "vlc", "mystery", "foot"]);
    assert!(dock[0].pinned && dock[0].running && dock[0].windows == 2);
    assert!(dock[1].pinned && !dock[1].running && dock[1].launching);
    assert!(!dock[2].pinned && dock[2].attention && dock[2].name == "VLC");
    assert_eq!(
        (dock[3].name.as_str(), dock[3].icon.as_str()),
        ("mystery", DEFAULT_ICON)
    );
    assert!(dock[4].launching && !dock[4].running && !dock[4].pinned);
    let json = serde_json::to_value(&dock[0]).unwrap_or_default();
    assert_eq!(
        json,
        json!({ "appId": "firefox", "name": "Firefox", "icon": "firefox", "pinned": true,
                "running": true, "windows": 2, "launching": false, "attention": false })
    );
}

#[test]
fn unpinning_a_running_app_moves_it_after_the_pinned_block() {
    let mut pinned: Vec<String> = ["firefox", "vlc", "files"].map(String::from).to_vec();
    let run = [running("vlc", 1, false), running("firefox", 1, false)];
    assert!(unpin(&mut pinned, "firefox"));
    assert!(!unpin(&mut pinned, "firefox"));
    let dock = build_dock(&pinned, &run, &[], info);
    let ids: Vec<&str> = dock.iter().map(|d| d.app_id.as_str()).collect();
    assert_eq!(ids, ["vlc", "files", "firefox"]);
    assert!(!dock[2].pinned && dock[2].running);
    assert!(pin(&mut pinned, "firefox"));
    assert!(!pin(&mut pinned, "firefox"));
    assert!(!pin(&mut pinned, ""));
    assert_eq!(pinned, ["vlc", "files", "firefox"]);
}

fn ws(id: i64, name: &str, windows: u32) -> Workspace {
    Workspace {
        id: WorkspaceId(id),
        name: name.into(),
        monitor: "eDP-1".into(),
        windows,
        occupied: windows > 0,
    }
}

#[test]
fn workspace_list() {
    let rows = workspace_rows(&[]);
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| !r.occupied));
    assert_eq!(rows[2].name, "3");

    let rows = workspace_rows(&[
        ws(-98, "special:minimized", 2),
        ws(1, "web", 1),
        ws(6, "6", 0),
        ws(1337, "huge", 1),
    ]);
    let ids: Vec<i64> = rows.iter().map(|r| r.ws_id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
    assert_eq!((rows[0].name.as_str(), rows[0].occupied), ("web", true));
    assert!(!rows[1].occupied && !rows[5].occupied);
    assert_eq!(
        serde_json::to_value(&rows[0]).unwrap_or_default(),
        json!({ "wsId": 1, "name": "web", "occupied": true })
    );
}

fn monitor() -> Monitor {
    Monitor {
        id: 0,
        name: "eDP-1".into(),
        description: String::new(),
        width: 1920,
        height: 1080,
        x: 0,
        y: 0,
        scale: 1.0,
        transform: 0,
        active_workspace: WorkspaceId(1),
        focused: true,
    }
}

fn win(ws: i64, rect: Option<(i32, i32, i32, i32)>) -> Toplevel {
    Toplevel {
        id: WindowId::new("0x1"),
        app_id: "x".into(),
        title: "x".into(),
        workspace: WorkspaceId(ws),
        floating: true,
        fullscreen: false,
        pid: None,
        focused: false,
        urgent: false,
        geometry: rect.map(|(x, y, w, h)| Rect { x, y, w, h }),
    }
}

#[test]
fn overlap() {
    let mons = [monitor()];
    let active = Some(WorkspaceId(1));
    let hit = |t: Toplevel| dock_overlapped(&[t], &mons, active);
    // Ends exactly where the strip starts (y 980): no overlap.
    assert!(!hit(win(1, Some((100, 100, 800, 880)))));
    // One pixel into the strip.
    assert!(hit(win(1, Some((100, 100, 800, 881)))));
    // Other workspace, unknown geometry, fullscreen: no.
    assert!(!hit(win(2, Some((0, 0, 1920, 1080)))));
    assert!(!hit(win(1, None)));
    let mut fs = win(1, Some((0, 0, 1920, 1080)));
    fs.fullscreen = true;
    assert!(!hit(fs));
    // Off to the side of the monitor: no.
    assert!(!hit(win(1, Some((1920, 0, 800, 1080)))));
    assert!(!dock_overlapped(&[], &mons, active));
    assert!(!dock_overlapped(
        &[win(1, Some((0, 0, 10, 2000)))],
        &[],
        active
    ));
}

#[test]
fn overlap_uses_logical_size_and_the_focused_monitor() {
    // 2256×1504 at 1.5 → 1504×1003 logical; the strip starts at y 903.
    let mut hidpi = monitor();
    hidpi.width = 2256;
    hidpi.height = 1504;
    hidpi.scale = 1.5;
    assert!(!dock_overlapped(
        &[win(1, Some((26, 52, 1400, 851)))],
        std::slice::from_ref(&hidpi),
        None
    ));
    assert!(dock_overlapped(
        &[win(1, Some((26, 52, 1400, 852)))],
        std::slice::from_ref(&hidpi),
        None
    ));
    // Second monitor to the right has the focus and shows workspace 2.
    let mut left = monitor();
    left.focused = false;
    let mut right = monitor();
    right.x = 1920;
    right.active_workspace = WorkspaceId(2);
    let mons = [left, right];
    assert!(!dock_overlapped(
        &[win(1, Some((0, 900, 500, 180)))],
        &mons,
        None
    ));
    assert!(dock_overlapped(
        &[win(2, Some((2000, 900, 500, 180)))],
        &mons,
        None
    ));
}

#[test]
fn placement_is_relative_to_the_workspace_monitor_in_logical_px() {
    // eDP-1 1920×1080 at 0,0; DP-1 3840×2160 at scale 2 right of it,
    // rotated 90° (1080×1920 logical), showing workspace 2.
    let left = monitor();
    let mut right = monitor();
    right.name = "DP-1".into();
    right.x = 1920;
    right.width = 3840;
    right.height = 2160;
    right.scale = 2.0;
    right.transform = 1;
    right.focused = false;
    let mons = [left, right];
    let mut ws2 = ws(2, "2", 1);
    ws2.monitor = "DP-1".into();
    let wss = [ws(1, "1", 1), ws2];
    assert_eq!(
        toplevel_geometry(&win(2, Some((2020, 300, 900, 1200))), &wss, &mons),
        Placement {
            x: 100,
            y: 300,
            width: 900,
            height: 1200,
            monitor_width: 1080,
            monitor_height: 1920,
            monitor: "DP-1".into(),
        }
    );
    let on_left = toplevel_geometry(&win(1, Some((40, 50, 600, 400))), &wss, &mons);
    assert_eq!((on_left.x, on_left.monitor.as_str()), (40, "eDP-1"));
    // Unknown workspace: the focused monitor; unknown geometry: zeros.
    let lost = toplevel_geometry(&win(7, None), &wss, &mons);
    assert_eq!(
        (
            lost.x,
            lost.width,
            lost.monitor_width,
            lost.monitor.as_str()
        ),
        (0, 0, 1920, "eDP-1")
    );
    assert_eq!(
        toplevel_geometry(&win(1, Some((1, 2, 3, 4))), &wss, &[]),
        Placement::default()
    );
}

#[test]
fn window_picking_cycles() {
    let a = WindowId::new("0xa");
    let b = WindowId::new("0xb");
    let c = WindowId::new("0xc");
    let list = [a.clone(), b.clone(), c.clone()];
    // App not focused: its most recent window.
    assert_eq!(pick_window(&list, None), Some(&a));
    assert_eq!(pick_window(&list, Some(&WindowId::new("0xz"))), Some(&a));
    // App focused: the least recent one, so presses cycle a → c → b → a.
    assert_eq!(pick_window(&list, Some(&a)), Some(&c));
    assert_eq!(
        pick_window(&[c.clone(), a.clone(), b.clone()], Some(&c)),
        Some(&b)
    );
    assert_eq!(pick_window(std::slice::from_ref(&a), Some(&a)), Some(&a));
    assert_eq!(pick_window(&[], Some(&a)), None);
}

#[test]
fn failure_messages_are_plain() {
    let spawn = |kind| LaunchError::Spawn {
        program: "firefox".into(),
        source: std::io::Error::from(kind),
    };
    assert_eq!(
        launch_failure_message("Firefox", &spawn(std::io::ErrorKind::NotFound)),
        "Firefox couldn't start: command not found"
    );
    assert_eq!(
        launch_failure_message("Firefox", &spawn(std::io::ErrorKind::PermissionDenied)),
        "Firefox couldn't start: permission denied"
    );
    assert_eq!(
        launch_failure_message("htop", &LaunchError::NoTerminal),
        "htop couldn't start: no terminal app is installed"
    );
}

#[test]
fn result_rows_have_exactly_the_model_roles() {
    let r = SearchResult {
        kind: crate::launcher::ResultKind::App,
        group: "Apps".into(),
        title: "Firefox".into(),
        subtitle: "Web Browser".into(),
        icon: "firefox".into(),
        target: "firefox".into(),
        score: 99,
    };
    assert_eq!(
        result_row(&r),
        json!({ "kind": "app", "group": "Apps", "title": "Firefox",
                "subtitle": "Web Browser", "icon": "firefox", "target": "firefox" })
    );
}
