//! [`WmState::apply`]: incremental updates from compositor events.

use super::{WmChange, WmState, count_on, set_count};
use crate::wm::{Toplevel, WindowId, WmEvent, Workspace, WorkspaceId};

impl WmState {
    /// Applies one event and returns the resulting model changes (often
    /// none: Hyprland sends legacy and `v2` forms of most events).
    pub fn apply(&mut self, event: &WmEvent) -> Vec<WmChange> {
        let mut out = Vec::new();
        match event {
            WmEvent::Workspace { name } => match self.ws_by_name(name) {
                Some(id) => self.set_active(id, &mut out),
                None => self.resync = true,
            },
            WmEvent::WorkspaceV2 { id, name } => {
                self.ensure_workspace(*id, name, &mut out);
                self.set_active(*id, &mut out);
            }
            WmEvent::FocusedMon { monitor, workspace } => {
                self.focus_monitor(monitor, &mut out);
                match self.ws_by_name(workspace) {
                    Some(id) => self.set_active(id, &mut out),
                    None => self.resync = true,
                }
            }
            WmEvent::FocusedMonV2 { monitor, workspace } => {
                self.focus_monitor(monitor, &mut out);
                if self.workspace(*workspace).is_none() {
                    self.resync = true;
                }
                self.set_active(*workspace, &mut out);
            }
            // The v2 form carries the address; the class/title pair adds nothing.
            WmEvent::ActiveWindow { .. } | WmEvent::WindowTitle { .. } => {}
            WmEvent::ActiveWindowV2 { id } => self.set_focus(id.clone(), &mut out),
            WmEvent::OpenWindow {
                id,
                workspace,
                class,
                title,
            } => {
                if self.toplevel(id).is_some() {
                    return out;
                }
                let Some(ws) = self.ws_by_name(workspace) else {
                    self.resync = true;
                    return out;
                };
                let t = Toplevel {
                    id: id.clone(),
                    app_id: class.clone(),
                    title: title.clone(),
                    workspace: ws,
                    floating: false,
                    fullscreen: false,
                    pid: None,
                    focused: self.focused.as_ref() == Some(id),
                    urgent: false,
                    geometry: None,
                };
                self.toplevels.push(t.clone());
                out.push(WmChange::ToplevelAdded(t));
                self.recount(ws, &mut out);
            }
            WmEvent::CloseWindow { id } => {
                let Some(pos) = self.toplevels.iter().position(|t| &t.id == id) else {
                    return out;
                };
                let t = self.toplevels.remove(pos);
                out.push(WmChange::ToplevelRemoved(t.id));
                self.recount(t.workspace, &mut out);
                if self.focused.as_ref() == Some(id) {
                    self.focused = None;
                    out.push(WmChange::FocusChanged(None));
                }
            }
            WmEvent::MoveWindow { id, workspace } => match self.ws_by_name(workspace) {
                Some(ws) => self.move_window(id, ws, &mut out),
                None => self.resync = true,
            },
            WmEvent::MoveWindowV2 { id, workspace, .. } => {
                if self.workspace(*workspace).is_none() {
                    self.resync = true;
                }
                self.move_window(id, *workspace, &mut out);
            }
            WmEvent::WindowTitleV2 { id, title } => {
                self.update_toplevel(id, &mut out, |t| t.title.clone_from(title));
            }
            WmEvent::Fullscreen { on } => {
                if let Some(id) = self.focused.clone() {
                    self.update_toplevel(&id, &mut out, |t| t.fullscreen = *on);
                }
            }
            WmEvent::ChangeFloatingMode { id, floating } => {
                self.update_toplevel(id, &mut out, |t| t.floating = *floating);
            }
            WmEvent::CreateWorkspace { name } => {
                // Named workspaces are added by the v2 event, which has the id.
                if self.ws_by_name(name).is_none()
                    && let Ok(id) = name.parse::<i64>()
                {
                    self.ensure_workspace(WorkspaceId(id), name, &mut out);
                }
            }
            WmEvent::CreateWorkspaceV2 { id, name } => self.ensure_workspace(*id, name, &mut out),
            WmEvent::DestroyWorkspace { name } => {
                if let Some(id) = self
                    .workspaces
                    .iter()
                    .find(|w| &w.name == name)
                    .map(|w| w.id)
                {
                    self.remove_workspace(id, &mut out);
                }
            }
            WmEvent::DestroyWorkspaceV2 { id, .. } => self.remove_workspace(*id, &mut out),
            WmEvent::RenameWorkspace { id, name } => {
                self.update_workspace(*id, &mut out, |w| w.name.clone_from(name));
            }
            WmEvent::MoveWorkspaceV2 { id, monitor, .. } => {
                self.update_workspace(*id, &mut out, |w| w.monitor.clone_from(monitor));
            }
            WmEvent::Urgent { id } => {
                if self.focused.as_ref() != Some(id) {
                    self.update_toplevel(id, &mut out, |t| t.urgent = true);
                }
            }
            WmEvent::MonitorAdded { .. }
            | WmEvent::MonitorRemoved { .. }
            | WmEvent::ConfigReloaded
            | WmEvent::Reconnected => self.resync = true,
            WmEvent::Unknown { .. } | WmEvent::Disconnected => {}
        }
        out
    }

    fn ws_by_name(&self, name: &str) -> Option<WorkspaceId> {
        self.workspaces
            .iter()
            .find(|w| w.name == name)
            .map(|w| w.id)
            .or_else(|| {
                // Unnamed workspaces are called by their id.
                let id = WorkspaceId(name.parse().ok()?);
                self.workspace(id).map(|w| w.id)
            })
    }

    fn focus_monitor(&mut self, name: &str, out: &mut Vec<WmChange>) {
        let known = self.monitors.iter().any(|m| m.name == name);
        if !known {
            self.resync = true; // the resnapshot brings the new output
        }
        let now = if known { name } else { "" };
        if self.active_output() != now {
            out.push(WmChange::ActiveOutputChanged(now.to_owned()));
        }
        for m in &mut self.monitors {
            m.focused = m.name == name;
        }
    }

    fn set_active(&mut self, id: WorkspaceId, out: &mut Vec<WmChange>) {
        if let Some(m) = self.monitors.iter_mut().find(|m| m.focused) {
            m.active_workspace = id;
        }
        if self.active != Some(id) {
            self.active = Some(id);
            out.push(WmChange::ActiveWorkspaceChanged(Some(id)));
        }
    }

    fn set_focus(&mut self, id: Option<WindowId>, out: &mut Vec<WmChange>) {
        if self.focused == id {
            return;
        }
        if let Some(old) = self.focused.take() {
            self.update_toplevel(&old, out, |t| t.focused = false);
        }
        if let Some(new) = &id {
            if self.toplevel(new).is_none() {
                self.resync = true;
            }
            self.update_toplevel(new, out, |t| {
                t.focused = true;
                t.urgent = false;
            });
        }
        self.focused.clone_from(&id);
        out.push(WmChange::FocusChanged(id));
    }

    fn ensure_workspace(&mut self, id: WorkspaceId, name: &str, out: &mut Vec<WmChange>) {
        if self.workspace(id).is_some() {
            return;
        }
        let mut ws = Workspace {
            id,
            name: name.to_owned(),
            monitor: self
                .focused_monitor()
                .map(|m| m.name.clone())
                .unwrap_or_default(),
            windows: 0,
            occupied: false,
        };
        set_count(&mut ws, count_on(&self.toplevels, id));
        let pos = self.workspaces.partition_point(|w| w.id < id);
        self.workspaces.insert(pos, ws.clone());
        out.push(WmChange::WorkspaceAdded(ws));
    }

    fn remove_workspace(&mut self, id: WorkspaceId, out: &mut Vec<WmChange>) {
        let Some(pos) = self.workspaces.iter().position(|w| w.id == id) else {
            return;
        };
        if self.toplevels.iter().any(|t| t.workspace == id) {
            // Hyprland only destroys empty workspaces; our view is stale.
            self.resync = true;
        }
        self.workspaces.remove(pos);
        out.push(WmChange::WorkspaceRemoved(id));
    }

    fn move_window(&mut self, id: &WindowId, ws: WorkspaceId, out: &mut Vec<WmChange>) {
        let Some(from) = self.toplevel(id).map(|t| t.workspace) else {
            return;
        };
        if from == ws {
            return;
        }
        self.update_toplevel(id, out, |t| t.workspace = ws);
        self.recount(from, out);
        self.recount(ws, out);
    }

    fn update_toplevel(
        &mut self,
        id: &WindowId,
        out: &mut Vec<WmChange>,
        f: impl FnOnce(&mut Toplevel),
    ) {
        if let Some(t) = self.toplevels.iter_mut().find(|t| &t.id == id) {
            let before = t.clone();
            f(t);
            if *t != before {
                out.push(WmChange::ToplevelChanged(t.clone()));
            }
        }
    }

    fn update_workspace(
        &mut self,
        id: WorkspaceId,
        out: &mut Vec<WmChange>,
        f: impl FnOnce(&mut Workspace),
    ) {
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == id) {
            let before = w.clone();
            f(w);
            if *w != before {
                out.push(WmChange::WorkspaceChanged(w.clone()));
            }
        } else {
            self.resync = true;
        }
    }

    fn recount(&mut self, id: WorkspaceId, out: &mut Vec<WmChange>) {
        let n = count_on(&self.toplevels, id);
        self.update_workspace(id, out, |w| set_count(w, n));
    }
}
