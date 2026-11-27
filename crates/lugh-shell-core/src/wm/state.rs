//! [`WmState`]: applies [`WmEvent`](super::WmEvent)s to a [`WmSnapshot`] and reports the
//! minimal model changes.

mod apply;
#[cfg(test)]
mod tests;

use super::{Monitor, Toplevel, WindowId, WmSnapshot, Workspace, WorkspaceId};

/// One change to forward to the QML models.
///
/// Changes come in an order that keeps the models consistent when applied
/// one by one: a workspace is added before windows that reference it and
/// removed after them.
///
/// The focused-app properties (`focusedAppId`, `focusedTitle`) follow from
/// [`WmChange::FocusChanged`] plus [`WmChange::ToplevelChanged`] of the
/// focused window (e.g. a title change); [`WmState::focused_toplevel`] gives
/// the current values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WmChange {
    /// A workspace appeared (insert sorted by id).
    WorkspaceAdded(Workspace),
    /// A workspace is gone.
    WorkspaceRemoved(WorkspaceId),
    /// A workspace's name, monitor or window count changed.
    WorkspaceChanged(Workspace),
    /// A window was mapped (append).
    ToplevelAdded(Toplevel),
    /// A window was closed.
    ToplevelRemoved(WindowId),
    /// A window's title, workspace, focus, floating, fullscreen or urgency changed.
    ToplevelChanged(Toplevel),
    /// The workspace on the focused monitor changed (`activeWorkspace`).
    ActiveWorkspaceChanged(Option<WorkspaceId>),
    /// Keyboard focus moved to another window, or to none.
    FocusChanged(Option<WindowId>),
    /// Another output has the focus (its connector name; empty when none
    /// is known).
    ActiveOutputChanged(String),
}

/// The window-manager state kept by the shell, updated incrementally.
#[derive(Debug, Clone, Default)]
pub struct WmState {
    workspaces: Vec<Workspace>,
    toplevels: Vec<Toplevel>,
    monitors: Vec<Monitor>,
    active: Option<WorkspaceId>,
    focused: Option<WindowId>,
    resync: bool,
}

impl WmState {
    /// An empty state; [`reset`](Self::reset) it from a snapshot.
    pub fn new() -> Self {
        Self::default()
    }

    /// A state initialised from a snapshot.
    pub fn from_snapshot(snapshot: WmSnapshot) -> Self {
        let mut state = Self::new();
        state.reset(snapshot);
        state
    }

    /// Workspaces, sorted by id.
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    /// Windows, in mapping order.
    pub fn toplevels(&self) -> &[Toplevel] {
        &self.toplevels
    }

    /// Outputs.
    pub fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }

    /// Connector name of the focused output (`eDP-1`); empty when unknown.
    pub fn active_output(&self) -> &str {
        self.focused_monitor().map_or("", |m| m.name.as_str())
    }

    /// Workspace on the focused monitor.
    pub fn active_workspace(&self) -> Option<WorkspaceId> {
        self.active
    }

    /// Focused window id.
    pub fn focused(&self) -> Option<&WindowId> {
        self.focused.as_ref()
    }

    /// Focused window.
    pub fn focused_toplevel(&self) -> Option<&Toplevel> {
        self.focused.as_ref().and_then(|id| self.toplevel(id))
    }

    /// A window by id.
    pub fn toplevel(&self, id: &WindowId) -> Option<&Toplevel> {
        self.toplevels.iter().find(|t| &t.id == id)
    }

    /// A workspace by id.
    pub fn workspace(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    /// Copies the current state out.
    pub fn snapshot(&self) -> WmSnapshot {
        WmSnapshot {
            workspaces: self.workspaces.clone(),
            toplevels: self.toplevels.clone(),
            monitors: self.monitors.clone(),
            active_workspace: self.active,
            focused: self.focused.clone(),
        }
    }

    /// Whether events since the last snapshot could not be applied exactly.
    /// Returns the flag and clears it; when `true`, take a fresh snapshot and
    /// [`reset`](Self::reset).
    pub fn take_resync(&mut self) -> bool {
        std::mem::take(&mut self.resync)
    }

    /// Replaces the state with `snapshot` and returns the difference.
    ///
    /// Window counts and per-window focus flags are recomputed so they agree
    /// with what incremental updates would produce.
    pub fn reset(&mut self, snapshot: WmSnapshot) -> Vec<WmChange> {
        let WmSnapshot {
            mut workspaces,
            mut toplevels,
            monitors,
            active_workspace,
            focused,
        } = snapshot;

        workspaces.sort_by_key(|w| w.id);
        workspaces.dedup_by_key(|w| w.id);
        for t in &mut toplevels {
            t.focused = focused.as_ref() == Some(&t.id);
            if t.focused {
                t.urgent = false;
            } else if self.toplevel(&t.id).is_some_and(|old| old.urgent) {
                // Snapshots do not carry urgency: keep what the events said.
                t.urgent = true;
            }
        }
        for w in &mut workspaces {
            set_count(w, count_on(&toplevels, w.id));
        }

        let mut out = Vec::new();
        for w in &workspaces {
            match self.workspace(w.id) {
                None => out.push(WmChange::WorkspaceAdded(w.clone())),
                Some(old) if old != w => out.push(WmChange::WorkspaceChanged(w.clone())),
                Some(_) => {}
            }
        }
        for old in &self.toplevels {
            if !toplevels.iter().any(|t| t.id == old.id) {
                out.push(WmChange::ToplevelRemoved(old.id.clone()));
            }
        }
        for t in &toplevels {
            match self.toplevel(&t.id) {
                None => out.push(WmChange::ToplevelAdded(t.clone())),
                Some(old) if old != t => out.push(WmChange::ToplevelChanged(t.clone())),
                Some(_) => {}
            }
        }
        for old in &self.workspaces {
            if !workspaces.iter().any(|w| w.id == old.id) {
                out.push(WmChange::WorkspaceRemoved(old.id));
            }
        }
        if self.active != active_workspace {
            out.push(WmChange::ActiveWorkspaceChanged(active_workspace));
        }
        if self.focused != focused {
            out.push(WmChange::FocusChanged(focused.clone()));
        }
        let output = monitors.iter().find(|m| m.focused).map(|m| m.name.as_str());
        if output.unwrap_or("") != self.active_output() {
            out.push(WmChange::ActiveOutputChanged(
                output.unwrap_or_default().to_owned(),
            ));
        }

        self.workspaces = workspaces;
        self.toplevels = toplevels;
        self.monitors = monitors;
        self.active = active_workspace;
        self.focused = focused;
        self.resync = false;
        out
    }

    fn focused_monitor(&self) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.focused)
    }
}

fn count_on(toplevels: &[Toplevel], ws: WorkspaceId) -> u32 {
    let n = toplevels.iter().filter(|t| t.workspace == ws).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn set_count(w: &mut Workspace, n: u32) {
    w.windows = n;
    w.occupied = n > 0;
}
