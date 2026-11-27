use super::*;
use crate::wm::WmEvent;

fn ws(id: i64) -> Workspace {
    Workspace {
        id: WorkspaceId(id),
        name: id.to_string(),
        monitor: "eDP-1".into(),
        windows: 0,
        occupied: false,
    }
}

fn win(addr: &str, app: &str, ws: i64) -> Toplevel {
    Toplevel {
        id: WindowId::new(addr),
        app_id: app.into(),
        title: app.into(),
        workspace: WorkspaceId(ws),
        floating: true,
        fullscreen: false,
        pid: Some(100),
        focused: false,
        urgent: false,
        geometry: None,
    }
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

fn state() -> WmState {
    WmState::from_snapshot(WmSnapshot {
        workspaces: vec![ws(2), ws(1)],
        toplevels: vec![win("0xa", "firefox", 1), win("0xb", "foot", 2)],
        monitors: vec![monitor()],
        active_workspace: Some(WorkspaceId(1)),
        focused: Some(WindowId::new("0xa")),
    })
}

fn id(s: &str) -> WindowId {
    WindowId::new(s)
}

#[test]
fn reset_normalises() {
    let s = state();
    assert_eq!(s.workspaces()[0].id, WorkspaceId(1));
    assert!(s.workspaces().iter().all(|w| w.occupied && w.windows == 1));
    assert!(s.toplevel(&id("0xa")).is_some_and(|t| t.focused));
    assert!(s.toplevel(&id("0xb")).is_some_and(|t| !t.focused));
    assert_eq!(
        s.focused_toplevel().map(|t| t.app_id.as_str()),
        Some("firefox")
    );
}

#[test]
fn reset_from_empty_lists_everything_in_order() {
    let mut s = WmState::new();
    let changes = s.reset(state().snapshot());
    assert!(matches!(changes[0], WmChange::WorkspaceAdded(_)));
    assert!(matches!(changes[1], WmChange::WorkspaceAdded(_)));
    assert!(matches!(changes[2], WmChange::ToplevelAdded(_)));
    assert_eq!(
        changes[changes.len() - 2..],
        [
            WmChange::FocusChanged(Some(id("0xa"))),
            WmChange::ActiveOutputChanged("eDP-1".into())
        ]
    );
    assert_eq!(s.active_output(), "eDP-1");
    // Same snapshot again: nothing to do.
    assert!(s.reset(state().snapshot()).is_empty());
}

#[test]
fn reset_diff_is_minimal() {
    let mut s = state();
    let mut snap = s.snapshot();
    snap.toplevels.retain(|t| t.id != id("0xb"));
    snap.workspaces.retain(|w| w.id != WorkspaceId(2));
    snap.toplevels[0].title = "New".into();
    let changes = s.reset(snap);
    assert_eq!(changes.len(), 3, "{changes:?}");
    assert_eq!(changes[0], WmChange::ToplevelRemoved(id("0xb")));
    assert!(matches!(&changes[1], WmChange::ToplevelChanged(t) if t.title == "New"));
    assert_eq!(changes[2], WmChange::WorkspaceRemoved(WorkspaceId(2)));
}

#[test]
fn open_move_close() {
    let mut s = state();
    let open = WmEvent::OpenWindow {
        id: id("0xc"),
        workspace: "1".into(),
        class: "vlc".into(),
        title: "VLC, the player >> x".into(),
    };
    let c = s.apply(&open);
    assert!(matches!(&c[0], WmChange::ToplevelAdded(t) if t.app_id == "vlc"));
    assert!(matches!(&c[1], WmChange::WorkspaceChanged(w) if w.windows == 2));
    assert!(s.apply(&open).is_empty(), "duplicate open is ignored");

    let mv = WmEvent::MoveWindowV2 {
        id: id("0xc"),
        workspace: WorkspaceId(2),
        name: "2".into(),
    };
    let c = s.apply(&mv);
    assert_eq!(c.len(), 3, "{c:?}");
    assert!(s.apply(&mv).is_empty());
    assert!(
        s.apply(&WmEvent::MoveWindow {
            id: id("0xc"),
            workspace: "2".into()
        })
        .is_empty()
    );

    let c = s.apply(&WmEvent::CloseWindow { id: id("0xc") });
    assert_eq!(c[0], WmChange::ToplevelRemoved(id("0xc")));
    assert!(matches!(&c[1], WmChange::WorkspaceChanged(w) if w.windows == 1));
    assert!(s.apply(&WmEvent::CloseWindow { id: id("0xc") }).is_empty());
    assert!(!s.take_resync());
}

#[test]
fn focus_moves_and_clears_urgency() {
    let mut s = state();
    let c = s.apply(&WmEvent::Urgent { id: id("0xb") });
    assert!(matches!(&c[0], WmChange::ToplevelChanged(t) if t.urgent));
    let c = s.apply(&WmEvent::ActiveWindowV2 {
        id: Some(id("0xb")),
    });
    assert_eq!(c.len(), 3);
    assert!(matches!(&c[0], WmChange::ToplevelChanged(t) if t.id == id("0xa") && !t.focused));
    assert!(matches!(&c[1], WmChange::ToplevelChanged(t) if t.focused && !t.urgent));
    assert_eq!(c[2], WmChange::FocusChanged(Some(id("0xb"))));
    assert!(
        s.apply(&WmEvent::ActiveWindowV2 {
            id: Some(id("0xb"))
        })
        .is_empty()
    );
    // Closing the focused window clears focus.
    let c = s.apply(&WmEvent::CloseWindow { id: id("0xb") });
    assert_eq!(c.last(), Some(&WmChange::FocusChanged(None)));
    assert!(s.apply(&WmEvent::ActiveWindowV2 { id: None }).is_empty());
}

#[test]
fn workspace_lifecycle() {
    let mut s = state();
    let c = s.apply(&WmEvent::CreateWorkspaceV2 {
        id: WorkspaceId(5),
        name: "5".into(),
    });
    assert!(
        matches!(&c[0], WmChange::WorkspaceAdded(w) if w.id == WorkspaceId(5) && w.monitor == "eDP-1")
    );
    assert!(
        s.apply(&WmEvent::CreateWorkspace { name: "5".into() })
            .is_empty()
    );
    assert_eq!(s.workspaces()[2].id, WorkspaceId(5));

    let c = s.apply(&WmEvent::WorkspaceV2 {
        id: WorkspaceId(5),
        name: "5".into(),
    });
    assert_eq!(
        c,
        vec![WmChange::ActiveWorkspaceChanged(Some(WorkspaceId(5)))]
    );
    assert!(s.apply(&WmEvent::Workspace { name: "5".into() }).is_empty());
    assert_eq!(s.monitors()[0].active_workspace, WorkspaceId(5));

    let c = s.apply(&WmEvent::RenameWorkspace {
        id: WorkspaceId(5),
        name: "music".into(),
    });
    assert!(matches!(&c[0], WmChange::WorkspaceChanged(w) if w.name == "music"));

    let c = s.apply(&WmEvent::DestroyWorkspaceV2 {
        id: WorkspaceId(5),
        name: "music".into(),
    });
    assert_eq!(c, vec![WmChange::WorkspaceRemoved(WorkspaceId(5))]);
    assert!(
        s.apply(&WmEvent::DestroyWorkspace {
            name: "music".into()
        })
        .is_empty()
    );
    assert!(!s.take_resync());
}

#[test]
fn named_workspace_create_waits_for_v2() {
    let mut s = state();
    assert!(
        s.apply(&WmEvent::CreateWorkspace {
            name: "special:magic".into()
        })
        .is_empty()
    );
    let c = s.apply(&WmEvent::CreateWorkspaceV2 {
        id: WorkspaceId(-98),
        name: "special:magic".into(),
    });
    assert_eq!(c.len(), 1);
    assert_eq!(s.workspaces()[0].id, WorkspaceId(-98));
}

#[test]
fn window_properties() {
    let mut s = state();
    let c = s.apply(&WmEvent::WindowTitleV2 {
        id: id("0xa"),
        title: "Docs — Firefox".into(),
    });
    assert!(matches!(&c[0], WmChange::ToplevelChanged(t) if t.title == "Docs — Firefox"));
    let c = s.apply(&WmEvent::Fullscreen { on: true });
    assert!(matches!(&c[0], WmChange::ToplevelChanged(t) if t.fullscreen));
    let c = s.apply(&WmEvent::ChangeFloatingMode {
        id: id("0xa"),
        floating: false,
    });
    assert!(matches!(&c[0], WmChange::ToplevelChanged(t) if !t.floating));
    assert!(s.apply(&WmEvent::WindowTitle { id: id("0xa") }).is_empty());
    // Unknown window: ignored, no panic.
    assert!(
        s.apply(&WmEvent::WindowTitleV2 {
            id: id("0xdead"),
            title: "x".into()
        })
        .is_empty()
    );
}

#[test]
fn unresolvable_events_request_resync() {
    let mut s = state();
    assert!(
        s.apply(&WmEvent::OpenWindow {
            id: id("0xd"),
            workspace: "nowhere".into(),
            class: "x".into(),
            title: "x".into(),
        })
        .is_empty()
    );
    assert!(s.take_resync());
    assert!(!s.take_resync());
    s.apply(&WmEvent::ConfigReloaded);
    assert!(s.take_resync());
    s.apply(&WmEvent::Reconnected);
    assert!(s.take_resync());
    s.apply(&WmEvent::MonitorAdded {
        name: "HDMI-A-1".into(),
    });
    assert!(s.take_resync());
    assert!(
        s.apply(&WmEvent::Unknown {
            name: "bell".into(),
            data: String::new()
        })
        .is_empty()
    );
    assert!(!s.take_resync());
}

#[test]
fn focused_monitor_switch() {
    let mut s = state();
    let mut snap = s.snapshot();
    let mut m2 = monitor();
    m2.id = 1;
    m2.name = "DP-1".into();
    m2.focused = false;
    m2.active_workspace = WorkspaceId(2);
    snap.monitors.push(m2);
    s.reset(snap);
    let c = s.apply(&WmEvent::FocusedMon {
        monitor: "DP-1".into(),
        workspace: "2".into(),
    });
    assert_eq!(
        c,
        vec![
            WmChange::ActiveOutputChanged("DP-1".into()),
            WmChange::ActiveWorkspaceChanged(Some(WorkspaceId(2)))
        ]
    );
    assert!(s.monitors()[1].focused && !s.monitors()[0].focused);
    assert_eq!(s.active_output(), "DP-1");
    assert!(
        s.apply(&WmEvent::FocusedMonV2 {
            monitor: "DP-1".into(),
            workspace: WorkspaceId(2)
        })
        .is_empty()
    );
    assert!(!s.take_resync());
}
