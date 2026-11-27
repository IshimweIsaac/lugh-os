//! Pure cores of the desktop services: no I/O, no locks, unit-tested.
//!
//! - [`match_app`]: window class → desktop-entry id.
//! - [`build_dock`]: pinned + running + launching → dock rows.
//! - [`workspace_rows`]: the workspace dots.
//! - [`dock_overlapped`]: does a window reach into the dock's strip.
//! - [`pick_window`]: which window "activate app" focuses.
//! - row types that serialize to the QML model roles.

use serde::Serialize;
use serde_json::{Value, json};

use crate::launch::LaunchError;
use crate::launcher::{DesktopEntry, SearchResult};
use crate::wm::{Monitor, Rect, Toplevel, WindowId, Workspace, WorkspaceId};

/// Icon for apps without one (same as the QML `apps.iconFor` fallback).
pub(crate) const DEFAULT_ICON: &str = "application-x-executable";
/// The hidden workspace minimized windows live on (docs/dev/hyprland.md).
pub(crate) const MINIMIZED_WORKSPACE: &str = "special:minimized";
/// Height of the strip at the bottom of the monitor the dock occupies.
pub(crate) const DOCK_ZONE_PX: i32 = 100;
/// Workspace dots always shown.
pub(crate) const MIN_WORKSPACES: i64 = 4;
/// Upper bound on workspace dots, whatever ids the compositor reports.
pub(crate) const MAX_WORKSPACES: i64 = 32;

/// `wm.workspaces` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct WsRow {
    #[serde(rename = "wsId")]
    pub(crate) ws_id: i64,
    pub(crate) name: String,
    pub(crate) occupied: bool,
}

/// `wm.toplevels` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TopRow {
    #[serde(rename = "winId")]
    pub(crate) win_id: String,
    #[serde(rename = "appId")]
    pub(crate) app_id: String,
    pub(crate) title: String,
    pub(crate) workspace: i64,
    pub(crate) focused: bool,
    /// Layout position relative to the origin of the window's monitor,
    /// logical px (0 when unknown).
    pub(crate) x: i32,
    pub(crate) y: i32,
    /// Size in logical px (0 when unknown).
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// Logical size of the window's monitor (0 when unknown).
    #[serde(rename = "monitorWidth")]
    pub(crate) monitor_width: i32,
    #[serde(rename = "monitorHeight")]
    pub(crate) monitor_height: i32,
    /// Connector name of the window's monitor (the Qt screen name); empty
    /// when unknown.
    pub(crate) monitor: String,
}

/// Where a window is, for the geometry roles of a `wm.toplevels` row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Placement {
    /// Window rectangle relative to the monitor origin, logical px.
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// Logical size of the monitor.
    pub(crate) monitor_width: i32,
    pub(crate) monitor_height: i32,
    /// Its connector name.
    pub(crate) monitor: String,
}

/// The window rectangle relative to the origin of the monitor its workspace
/// lives on (else the focused monitor, else the first). Hyprland reports
/// window and monitor positions in the global layout in logical px, and the
/// monitor's mode in physical px ([`Monitor::logical_rect`] scales it), so
/// the result is in logical px on scaled outputs too. Numbers are 0 and the
/// name empty when unknown.
pub(crate) fn toplevel_geometry(
    t: &Toplevel,
    workspaces: &[Workspace],
    monitors: &[Monitor],
) -> Placement {
    let on = workspaces
        .iter()
        .find(|w| w.id == t.workspace)
        .map(|w| w.monitor.as_str())
        .filter(|m| !m.is_empty());
    let mon = on
        .and_then(|name| monitors.iter().find(|m| m.name == name))
        .or_else(|| monitors.iter().find(|m| m.focused))
        .or(monitors.first());
    let Some(mon) = mon else {
        return Placement::default();
    };
    let r = mon.logical_rect();
    let g = t.geometry.unwrap_or_default();
    let (x, y) = if t.geometry.is_some() {
        (g.x - r.x, g.y - r.y)
    } else {
        (0, 0)
    };
    Placement {
        x,
        y,
        width: g.w,
        height: g.h,
        monitor_width: r.w,
        monitor_height: r.h,
        monitor: mon.name.clone(),
    }
}

/// `apps.installed` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct InstalledRow {
    #[serde(rename = "appId")]
    pub(crate) app_id: String,
    pub(crate) name: String,
    #[serde(rename = "genericName")]
    pub(crate) generic_name: String,
    pub(crate) icon: String,
    pub(crate) keywords: String,
}

/// `apps.dock` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct DockItem {
    #[serde(rename = "appId")]
    pub(crate) app_id: String,
    pub(crate) name: String,
    pub(crate) icon: String,
    pub(crate) pinned: bool,
    pub(crate) running: bool,
    pub(crate) windows: u32,
    pub(crate) launching: bool,
    pub(crate) attention: bool,
}

/// `launcher.recent` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RecentRow {
    #[serde(rename = "appId")]
    pub(crate) app_id: String,
    pub(crate) name: String,
    pub(crate) icon: String,
}

/// The windows of one app, for [`build_dock`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppWindows {
    pub(crate) app_id: String,
    pub(crate) windows: u32,
    pub(crate) urgent: bool,
}

/// Finds the desktop entry a window belongs to, from its class (Wayland
/// `app_id` / X11 class). Passes, each over all entries, first hit wins:
///
/// 1. the class is the entry id (`firefox` → `firefox.desktop`);
/// 2. the class is the entry's `StartupWMClass`, exactly, then ignoring case;
/// 3. ignoring case: the class is the id, or the last dot-segment of the id
///    (`foot` → `org.codeberg.dnkl.foot`), or the id is the last dot-segment
///    of the class (`org.mozilla.firefox` → `firefox`).
pub(crate) fn match_app<'a>(entries: &'a [DesktopEntry], class: &str) -> Option<&'a str> {
    if class.is_empty() {
        return None;
    }
    let last = |s: &str| -> String { s.rsplit('.').next().unwrap_or(s).to_owned() };
    let class_last = class.rsplit('.').next().unwrap_or(class);
    let find = |pred: &dyn Fn(&DesktopEntry) -> bool| {
        entries.iter().find(|e| pred(e)).map(|e| e.id.as_str())
    };
    find(&|e| e.id == class)
        .or_else(|| find(&|e| e.startup_wm_class.as_deref() == Some(class)))
        .or_else(|| {
            find(&|e| {
                e.startup_wm_class
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case(class))
            })
        })
        .or_else(|| find(&|e| e.id.eq_ignore_ascii_case(class)))
        .or_else(|| find(&|e| e.id.contains('.') && last(&e.id).eq_ignore_ascii_case(class)))
        .or_else(|| {
            find(&|e| class_last.len() < class.len() && e.id.eq_ignore_ascii_case(class_last))
        })
}

/// Builds the dock: pinned apps in their order (ids that are not installed
/// are skipped), then running apps that are not pinned in the order their
/// first window appeared, then apps that are still starting.
///
/// `info` gives the display name and icon of an installed app.
pub(crate) fn build_dock(
    pinned: &[String],
    running: &[AppWindows],
    launching: &[&str],
    info: impl Fn(&str) -> Option<(String, String)>,
) -> Vec<DockItem> {
    let mut out: Vec<DockItem> = Vec::with_capacity(pinned.len() + running.len());
    let is_launching = |id: &str| launching.contains(&id);
    for id in pinned {
        if out.iter().any(|d| &d.app_id == id) {
            continue;
        }
        let Some((name, icon)) = info(id) else {
            continue;
        };
        let r = running.iter().find(|r| &r.app_id == id);
        out.push(DockItem {
            app_id: id.clone(),
            name,
            icon,
            pinned: true,
            running: r.is_some(),
            windows: r.map_or(0, |r| r.windows),
            launching: is_launching(id),
            attention: r.is_some_and(|r| r.urgent),
        });
    }
    for r in running {
        if r.app_id.is_empty() || out.iter().any(|d| d.app_id == r.app_id) {
            continue;
        }
        let (name, icon) =
            info(&r.app_id).unwrap_or_else(|| (r.app_id.clone(), DEFAULT_ICON.to_owned()));
        out.push(DockItem {
            app_id: r.app_id.clone(),
            name,
            icon,
            pinned: false,
            running: true,
            windows: r.windows,
            launching: is_launching(&r.app_id),
            attention: r.urgent,
        });
    }
    for id in launching {
        if out.iter().any(|d| d.app_id == *id) {
            continue;
        }
        if let Some((name, icon)) = info(id) {
            out.push(DockItem {
                app_id: (*id).to_owned(),
                name,
                icon,
                pinned: false,
                running: false,
                windows: 0,
                launching: true,
                attention: false,
            });
        }
    }
    out
}

/// Adds `id` at the end of the pinned list. Returns whether it changed.
pub(crate) fn pin(pinned: &mut Vec<String>, id: &str) -> bool {
    if id.is_empty() || pinned.iter().any(|p| p == id) {
        return false;
    }
    pinned.push(id.to_owned());
    true
}

/// Removes `id` from the pinned list. Returns whether it changed.
pub(crate) fn unpin(pinned: &mut Vec<String>, id: &str) -> bool {
    let before = pinned.len();
    pinned.retain(|p| p != id);
    pinned.len() != before
}

/// The workspace dots: ids `1..=max(4, highest regular id)`, capped at
/// [`MAX_WORKSPACES`]. Special workspaces are skipped; ids the compositor
/// does not have (yet) are listed as empty and named by their number.
pub(crate) fn workspace_rows(workspaces: &[Workspace]) -> Vec<WsRow> {
    let highest = workspaces
        .iter()
        .map(|w| w.id.0)
        .filter(|&id| (1..=MAX_WORKSPACES).contains(&id))
        .max()
        .unwrap_or(0);
    (1..=highest.max(MIN_WORKSPACES))
        .map(|id| match workspaces.iter().find(|w| w.id.0 == id) {
            Some(w) => WsRow {
                ws_id: id,
                name: w.name.clone(),
                occupied: w.occupied,
            },
            None => WsRow {
                ws_id: id,
                name: id.to_string(),
                occupied: false,
            },
        })
        .collect()
}

/// Whether a window overlaps the dock's strip: a non-fullscreen window on
/// the workspace shown on the focused monitor whose rectangle reaches into
/// the bottom [`DOCK_ZONE_PX`] of that monitor. Windows without known
/// geometry do not count.
pub(crate) fn dock_overlapped(
    toplevels: &[Toplevel],
    monitors: &[Monitor],
    active: Option<WorkspaceId>,
) -> bool {
    let Some(mon) = monitors.iter().find(|m| m.focused).or(monitors.first()) else {
        return false;
    };
    let ws = if mon.active_workspace.0 > 0 {
        mon.active_workspace
    } else {
        match active {
            Some(ws) => ws,
            None => return false,
        }
    };
    let area = mon.logical_rect();
    let zone = Rect {
        x: area.x,
        y: area.y + area.h - DOCK_ZONE_PX.min(area.h),
        w: area.w,
        h: DOCK_ZONE_PX.min(area.h),
    };
    toplevels.iter().any(|t| {
        t.workspace == ws && !t.fullscreen && t.geometry.is_some_and(|g| g.intersects(&zone))
    })
}

/// Which window "activate this app" focuses. `by_recency` are the app's
/// windows, most recently focused first. When the app already has the focus
/// the least recently focused one is chosen, so repeated activation cycles
/// through all of them; otherwise the most recent one.
pub(crate) fn pick_window<'a>(
    by_recency: &'a [WindowId],
    focused: Option<&WindowId>,
) -> Option<&'a WindowId> {
    let has_focus = focused.is_some_and(|f| by_recency.contains(f));
    if has_focus {
        by_recency.last()
    } else {
        by_recency.first()
    }
}

/// `launcher.results` row: exactly `{kind, group, title, subtitle, icon, target}`.
pub(crate) fn result_row(r: &SearchResult) -> Value {
    json!({
        "kind": r.kind.as_str(),
        "group": r.group,
        "title": r.title,
        "subtitle": r.subtitle,
        "icon": r.icon,
        "target": r.target,
    })
}

/// The plain-language text of `apps.launchFailed`:
/// "Firefox couldn't start: command not found".
pub(crate) fn launch_failure_message(name: &str, error: &LaunchError) -> String {
    let why = match error {
        LaunchError::Spawn { source, .. } => match source.kind() {
            std::io::ErrorKind::NotFound => "command not found",
            std::io::ErrorKind::PermissionDenied => "permission denied",
            _ => "the system could not run it",
        },
        LaunchError::NoTerminal => "no terminal app is installed",
        LaunchError::InvalidExec { .. } | LaunchError::EmptyCommand => {
            "its launcher entry is broken"
        }
    };
    format!("{name} couldn't start: {why}")
}

#[cfg(test)]
mod tests;
