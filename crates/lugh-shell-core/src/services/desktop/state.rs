//! Everything behind the hub's mutex, and the `sync_*` functions that turn it
//! into patches.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::lock;
use super::model::{
    self, AppWindows, DEFAULT_ICON, DockItem, InstalledRow, RecentRow, TopRow, WsRow,
};
use crate::launcher::{Launcher, Provider, Query, ResultKind, SearchResult, fold, groups};
use crate::services::Sink;
use crate::wm::{WindowId, WmChange, WmState};

/// Apps in `launcher.recent`.
const RECENT_APPS: usize = 5;

/// A window as the launcher's "Open windows" group sees it.
#[derive(Debug)]
struct WindowEntry {
    win_id: String,
    title: String,
    icon: String,
    /// Folded title and app name, for matching.
    hay: String,
}

/// Launcher provider over the open windows ("Switch to window").
#[derive(Debug)]
struct WindowsProvider {
    feed: Arc<Mutex<Vec<WindowEntry>>>,
}

impl Provider for WindowsProvider {
    fn search(&self, q: &Query) -> Vec<SearchResult> {
        if q.folded.chars().count() < 2 {
            return Vec::new();
        }
        let feed = lock(&self.feed);
        feed.iter()
            .filter(|w| w.hay.contains(q.folded.as_str()))
            .take(q.limit)
            .enumerate()
            .map(|(i, w)| SearchResult {
                kind: ResultKind::Window,
                group: groups::WINDOWS.into(),
                title: w.title.clone(),
                subtitle: "Switch to window".into(),
                icon: w.icon.clone(),
                target: w.win_id.clone(),
                score: -i64::try_from(i).unwrap_or(i64::MAX),
            })
            .collect()
    }
}

fn rows<T: serde::Serialize>(v: &[T]) -> Value {
    serde_json::to_value(v).unwrap_or_else(|_| Value::Array(Vec::new()))
}

/// Desktop id for a window class, cached until the index changes. A free
/// function so callers can borrow other fields of [`State`] meanwhile.
fn resolve(resolved: &mut HashMap<String, String>, launcher: &Launcher, class: &str) -> String {
    if let Some(id) = resolved.get(class) {
        return id.clone();
    }
    let id = model::match_app(launcher.index().entries(), class)
        .unwrap_or(class)
        .to_owned();
    resolved.insert(class.to_owned(), id.clone());
    id
}

/// Display name and icon of an installed app.
fn app_info(launcher: &Launcher, id: &str) -> Option<(String, String)> {
    launcher.index().get(id).map(|e| {
        (
            e.name.clone(),
            e.icon.clone().unwrap_or_else(|| DEFAULT_ICON.to_owned()),
        )
    })
}

#[derive(Debug)]
pub(super) struct State {
    pub(super) wm: WmState,
    /// A snapshot has been applied and the event socket is up.
    pub(super) available: bool,
    pub(super) launcher: Launcher,
    /// Window class → desktop id (or the class itself when nothing matches).
    pub(super) resolved: HashMap<String, String>,
    /// Windows, most recently focused first.
    focus_order: Vec<WindowId>,
    /// Apps being started: (app id, token of the start).
    pub(super) launching: Vec<(String, u64)>,
    pub(super) next_token: u64,
    feed: Arc<Mutex<Vec<WindowEntry>>>,

    // What the UI has.
    pub(super) v_available: bool,
    v_workspaces: Vec<WsRow>,
    pub(super) v_active: i64,
    v_focus: [String; 3],
    v_toplevels: Vec<TopRow>,
    v_overlap: bool,
    v_output: String,
    v_installed: Vec<InstalledRow>,
    v_dock: Vec<DockItem>,
    v_recent: Vec<RecentRow>,
    pub(super) query: String,
    pub(super) results: Vec<SearchResult>,
}

impl State {
    pub(super) fn new(mut launcher: Launcher) -> Self {
        let feed = Arc::new(Mutex::new(Vec::new()));
        launcher.add_provider(Box::new(WindowsProvider {
            feed: Arc::clone(&feed),
        }));
        Self {
            wm: WmState::new(),
            available: false,
            launcher,
            resolved: HashMap::new(),
            focus_order: Vec::new(),
            launching: Vec::new(),
            next_token: 0,
            feed,
            v_available: false,
            v_workspaces: Vec::new(),
            v_active: 1,
            v_focus: Default::default(),
            v_toplevels: Vec::new(),
            v_overlap: false,
            v_output: String::new(),
            v_installed: Vec::new(),
            v_dock: Vec::new(),
            v_recent: Vec::new(),
            query: String::new(),
            results: Vec::new(),
        }
    }

    /// Follows model changes that the views do not capture: focus history
    /// and "a window of the app being started appeared".
    pub(super) fn note(&mut self, changes: &[WmChange]) {
        for c in changes {
            match c {
                WmChange::FocusChanged(Some(id)) => {
                    self.focus_order.retain(|w| w != id);
                    self.focus_order.insert(0, id.clone());
                }
                WmChange::ToplevelRemoved(id) => self.focus_order.retain(|w| w != id),
                WmChange::ToplevelAdded(t) if !self.launching.is_empty() => {
                    let app = resolve(&mut self.resolved, &self.launcher, &t.app_id);
                    self.launching.retain(|(id, _)| *id != app);
                }
                _ => {}
            }
        }
    }

    /// `wm` service state from the published views.
    pub(super) fn wm_state(&self) -> Value {
        json!({
            "available": self.v_available,
            "workspaces": rows(&self.v_workspaces),
            "activeWorkspace": self.v_active,
            "focusedAppId": self.v_focus[0],
            "focusedAppName": self.v_focus[1],
            "focusedTitle": self.v_focus[2],
            "toplevels": rows(&self.v_toplevels),
            "dockOverlapped": self.v_overlap,
            "activeOutput": self.v_output,
        })
    }

    pub(super) fn apps_state(&self) -> Value {
        json!({ "installed": rows(&self.v_installed), "dock": rows(&self.v_dock) })
    }

    pub(super) fn launcher_state(&self) -> Value {
        json!({
            "query": self.query,
            "searching": false,
            "results": self.results.iter().map(model::result_row).collect::<Vec<_>>(),
            "recent": rows(&self.v_recent),
        })
    }

    /// Rebuilds the `wm` views and patches what differs, then refreshes the
    /// dock. (Title storms are held back by the caller.)
    pub(super) fn sync_wm(&mut self, sink: &Sink, pinned: &[String]) {
        let mut patch = Map::new();
        if self.v_available != self.available {
            self.v_available = self.available;
            patch.insert("available".into(), self.available.into());
        }
        let workspaces = model::workspace_rows(self.wm.workspaces());
        if workspaces != self.v_workspaces {
            patch.insert("workspaces".into(), rows(&workspaces));
            self.v_workspaces = workspaces;
        }
        // While a special workspace is shown, keep the last regular one.
        if let Some(active) = self.wm.active_workspace().filter(|w| w.0 > 0)
            && active.0 != self.v_active
        {
            self.v_active = active.0;
            patch.insert("activeWorkspace".into(), active.0.into());
        }

        let wins = self.wm.toplevels();
        let mut toplevels = Vec::with_capacity(wins.len());
        let mut feed = Vec::with_capacity(wins.len());
        let mut focus: [String; 3] = Default::default();
        for t in wins {
            let app_id = resolve(&mut self.resolved, &self.launcher, &t.app_id);
            let info = app_info(&self.launcher, &app_id);
            let name = info
                .as_ref()
                .map_or_else(|| app_id.clone(), |i| i.0.clone());
            if t.focused {
                focus = [app_id.clone(), name.clone(), t.title.clone()];
            }
            feed.push(WindowEntry {
                win_id: t.id.as_str().to_owned(),
                title: if t.title.is_empty() {
                    name.clone()
                } else {
                    t.title.clone()
                },
                icon: info.map_or_else(|| DEFAULT_ICON.to_owned(), |i| i.1),
                hay: fold(&format!("{} {name}", t.title)),
            });
            let at = model::toplevel_geometry(t, self.wm.workspaces(), self.wm.monitors());
            toplevels.push(TopRow {
                win_id: t.id.as_str().to_owned(),
                app_id,
                title: t.title.clone(),
                workspace: t.workspace.0,
                focused: t.focused,
                x: at.x,
                y: at.y,
                width: at.width,
                height: at.height,
                monitor_width: at.monitor_width,
                monitor_height: at.monitor_height,
                monitor: at.monitor,
            });
        }
        for (i, key) in ["focusedAppId", "focusedAppName", "focusedTitle"]
            .into_iter()
            .enumerate()
        {
            if focus[i] != self.v_focus[i] {
                patch.insert(key.into(), focus[i].clone().into());
            }
        }
        self.v_focus = focus;
        if toplevels != self.v_toplevels {
            patch.insert("toplevels".into(), rows(&toplevels));
            self.v_toplevels = toplevels;
            *lock(&self.feed) = feed;
        }
        let overlap = model::dock_overlapped(
            self.wm.toplevels(),
            self.wm.monitors(),
            self.wm.active_workspace(),
        );
        if overlap != self.v_overlap {
            self.v_overlap = overlap;
            patch.insert("dockOverlapped".into(), overlap.into());
        }
        if self.wm.active_output() != self.v_output {
            self.v_output = self.wm.active_output().to_owned();
            patch.insert("activeOutput".into(), self.v_output.clone().into());
        }
        if !patch.is_empty() {
            sink.patch("wm", Value::Object(patch));
        }
        self.sync_dock(sink, pinned);
    }

    pub(super) fn sync_dock(&mut self, sink: &Sink, pinned: &[String]) {
        let mut running: Vec<AppWindows> = Vec::new();
        for t in self.wm.toplevels() {
            let app_id = resolve(&mut self.resolved, &self.launcher, &t.app_id);
            match running.iter_mut().find(|r| r.app_id == app_id) {
                Some(r) => {
                    r.windows += 1;
                    r.urgent |= t.urgent;
                }
                None => running.push(AppWindows {
                    app_id,
                    windows: 1,
                    urgent: t.urgent,
                }),
            }
        }
        let launching: Vec<&str> = self.launching.iter().map(|(id, _)| id.as_str()).collect();
        let dock = model::build_dock(pinned, &running, &launching, |id| {
            app_info(&self.launcher, id)
        });
        if dock != self.v_dock {
            sink.patch("apps", json!({ "dock": rows(&dock) }));
            self.v_dock = dock;
        }
    }

    pub(super) fn sync_installed(&mut self, sink: &Sink) {
        let mut installed: Vec<InstalledRow> = self
            .launcher
            .index()
            .entries()
            .iter()
            .map(|e| InstalledRow {
                app_id: e.id.clone(),
                name: e.name.clone(),
                generic_name: e.generic_name.clone().unwrap_or_default(),
                icon: e.icon.clone().unwrap_or_else(|| DEFAULT_ICON.to_owned()),
                keywords: e.keywords.join(" "),
            })
            .collect();
        installed.sort_by_cached_key(|r| (r.name.to_lowercase(), r.app_id.clone()));
        if installed != self.v_installed {
            sink.patch("apps", json!({ "installed": rows(&installed) }));
            self.v_installed = installed;
        }
    }

    pub(super) fn sync_recent(&mut self, sink: &Sink) {
        let recent: Vec<RecentRow> = self
            .launcher
            .recent(RECENT_APPS)
            .into_iter()
            .map(|r| RecentRow {
                app_id: r.app_id,
                name: r.name,
                icon: r.icon,
            })
            .collect();
        if recent != self.v_recent {
            sink.patch("launcher", json!({ "recent": rows(&recent) }));
            self.v_recent = recent;
        }
    }

    pub(super) fn record_launch(&mut self, sink: &Sink, app_id: &str) {
        if let Err(e) = self.launcher.record_launch(app_id) {
            tracing::debug!(%e, "launch history not saved");
        }
        self.sync_recent(sink);
    }

    /// The app's windows, most recently focused first (never-focused ones
    /// last, in mapping order).
    pub(super) fn windows_of(&mut self, app_id: &str) -> Vec<WindowId> {
        let mut mine: Vec<WindowId> = Vec::new();
        for t in self.wm.toplevels() {
            if resolve(&mut self.resolved, &self.launcher, &t.app_id) == app_id {
                mine.push(t.id.clone());
            }
        }
        mine.sort_by_key(|id| {
            self.focus_order
                .iter()
                .position(|w| w == id)
                .unwrap_or(usize::MAX)
        });
        mine
    }
}
