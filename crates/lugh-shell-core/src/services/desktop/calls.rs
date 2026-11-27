//! The calls of the `wm`, `apps` and `launcher` services.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::Inner;
use super::model::{self, MINIMIZED_WORKSPACE};
use crate::launch::{LaunchError, LaunchRequest, exec_to_argv, find_program};
use crate::launcher::ResultKind;
use crate::services::CallError;
use crate::wm::{CompositorAdapter, WindowId, WmError, WorkspaceId};

/// How long a dock item stays `launching` without a window appearing.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(10);
/// Launcher results per query.
const RESULT_LIMIT: usize = 50;

fn regular_workspace(ws: i64) -> Result<WorkspaceId, CallError> {
    if (1..=model::MAX_WORKSPACES).contains(&ws) {
        Ok(WorkspaceId(ws))
    } else {
        Err(CallError::BadArgs(format!("no workspace {ws}")))
    }
}

fn no_window(win: &str) -> CallError {
    CallError::Failed(format!("no window {win}"))
}

impl Inner {
    // ---- wm calls --------------------------------------------------------

    /// Runs a compositor request off the caller's thread; failures are logged.
    fn compositor_job(
        &self,
        what: &'static str,
        job: impl FnOnce(&dyn CompositorAdapter) -> Result<(), WmError> + Send + 'static,
    ) -> Result<(), CallError> {
        let adapter = self
            .adapter
            .clone()
            .ok_or_else(|| CallError::Failed("no compositor in this session".into()))?;
        self.ctx.runtime.spawn_blocking(move || {
            if let Err(e) = job(adapter.as_ref()) {
                tracing::warn!(%e, what, "compositor request failed");
            }
        });
        Ok(())
    }

    pub(crate) fn switch_workspace(&self, ws: i64) -> Result<(), CallError> {
        let ws = regular_workspace(ws)?;
        self.compositor_job("switch workspace", move |a| a.switch_workspace(ws))
    }

    /// Focuses a window. One sitting on `special:minimized` is moved back to
    /// the active workspace first.
    pub(crate) fn activate_window(&self, win: &str) -> Result<(), CallError> {
        let id = WindowId::new(win);
        let restore_to = {
            let st = self.state();
            let t = st.wm.toplevel(&id).ok_or_else(|| no_window(win))?;
            let minimized = st
                .wm
                .workspace(t.workspace)
                .is_some_and(|w| w.name == MINIMIZED_WORKSPACE);
            minimized.then(|| WorkspaceId(st.v_active))
        };
        self.compositor_job("activate window", move |a| {
            if let Some(ws) = restore_to {
                a.move_to_workspace(&id, ws)?;
            }
            a.activate(&id)
        })
    }

    /// Moves a window to a regular workspace without following it (the
    /// overview's drag and drop).
    pub(crate) fn move_window_to_workspace(&self, win: &str, ws: i64) -> Result<(), CallError> {
        let ws = regular_workspace(ws)?;
        let id = WindowId::new(win);
        if self.state().wm.toplevel(&id).is_none() {
            return Err(no_window(win));
        }
        self.compositor_job("move window to workspace", move |a| {
            a.move_to_workspace(&id, ws)
        })
    }

    pub(crate) fn close_window(&self, win: &str) -> Result<(), CallError> {
        let id = WindowId::new(win);
        self.compositor_job("close window", move |a| a.close(&id))
    }

    // ---- apps calls ------------------------------------------------------

    /// Focuses the app's most recently used window (cycling when the app
    /// already has the focus), or starts it. Returns whether it was started.
    pub(crate) fn activate_app(self: &Arc<Self>, app_id: &str) -> Result<bool, CallError> {
        let target = {
            let mut st = self.state();
            let windows = st.windows_of(app_id);
            model::pick_window(&windows, st.wm.focused()).cloned()
        };
        match target {
            Some(win) => self.activate_window(win.as_str()).map(|()| false),
            None => self.launch_app(app_id).map(|()| true),
        }
    }

    /// Starts a new instance in its own scope. The dock item is `launching`
    /// until a window of the app appears, the start fails, or 10 s pass.
    pub(crate) fn launch_app(self: &Arc<Self>, app_id: &str) -> Result<(), CallError> {
        let pinned = self.pinned();
        let (request, name, token) = {
            let mut st = self.state();
            let Some(entry) = st.launcher.index().get(app_id).cloned() else {
                drop(st);
                let message = format!("{app_id} isn't installed");
                self.launch_failed(app_id, &message);
                return Err(CallError::Failed(message));
            };
            let argv = match entry.exec.as_deref() {
                Some(exec) => exec_to_argv(
                    exec,
                    &[],
                    &[],
                    entry.icon.as_deref(),
                    &entry.name,
                    Some(&entry.path),
                ),
                None => Err(LaunchError::EmptyCommand),
            };
            let argv = match argv {
                Ok(argv) => argv,
                Err(e) => {
                    drop(st);
                    let message = model::launch_failure_message(&entry.name, &e);
                    self.launch_failed(app_id, &message);
                    return Err(CallError::Failed(e.to_string()));
                }
            };
            let request = LaunchRequest {
                app_id: entry.id.clone(),
                exec: argv,
                terminal: entry.terminal,
                working_dir: entry.working_dir.as_deref().map(PathBuf::from),
                env: Vec::new(),
                description: Some(entry.name.clone()),
            };
            st.next_token += 1;
            let token = st.next_token;
            st.launching.push((entry.id.clone(), token));
            st.sync_dock(&self.sink, &pinned);
            st.record_launch(&self.sink, &entry.id);
            (request, entry.name, token)
        };

        let me = Arc::clone(self);
        self.ctx.runtime.spawn_blocking(move || {
            if let Err(e) = me.apps.launch(&request) {
                tracing::warn!(%e, app = %request.app_id, "app did not start");
                me.end_launching(token);
                me.launch_failed(&request.app_id, &model::launch_failure_message(&name, &e));
            }
        });
        let weak = Arc::downgrade(self);
        self.ctx.runtime.spawn(async move {
            tokio::time::sleep(LAUNCH_TIMEOUT).await;
            if let Some(me) = weak.upgrade() {
                me.end_launching(token);
            }
        });
        Ok(())
    }

    fn end_launching(&self, token: u64) {
        let pinned = self.pinned();
        let mut st = self.state();
        let before = st.launching.len();
        st.launching.retain(|(_, t)| *t != token);
        if st.launching.len() != before {
            st.sync_dock(&self.sink, &pinned);
        }
    }

    fn launch_failed(&self, app_id: &str, message: &str) {
        self.sink
            .signal("apps", "launchFailed", vec![app_id.into(), message.into()]);
    }

    /// Closes every window of the app.
    pub(crate) fn quit_app(&self, app_id: &str) -> Result<(), CallError> {
        let windows = self.state().windows_of(app_id);
        if windows.is_empty() {
            return Ok(());
        }
        self.compositor_job("quit app", move |a| {
            let mut result = Ok(());
            for w in &windows {
                if let Err(e) = a.close(w) {
                    result = Err(e);
                }
            }
            result
        })
    }

    /// Pins or unpins an app and saves `desktop.toml`.
    pub(crate) fn set_pinned(&self, app_id: &str, pinned: bool) {
        let mut changed = false;
        let config = self.ctx.update_config(|c| {
            changed = if pinned {
                model::pin(&mut c.dock.pinned, app_id)
            } else {
                model::unpin(&mut c.dock.pinned, app_id)
            };
        });
        if changed {
            self.state().sync_dock(&self.sink, &config.dock.pinned);
        }
    }

    /// Re-reads the app directories if their mtimes changed.
    pub(crate) fn rescan(self: &Arc<Self>) {
        let me = Arc::clone(self);
        self.ctx.runtime.spawn_blocking(move || {
            let pinned = me.pinned();
            let mut st = me.state();
            if !st.launcher.rescan() {
                return;
            }
            st.resolved.clear();
            st.sync_installed(&me.sink);
            st.sync_wm(&me.sink, &pinned);
            st.sync_recent(&me.sink);
        });
    }

    // ---- launcher calls --------------------------------------------------

    /// Searches inside the call (well under a millisecond) and answers with
    /// one patch carrying the query it belongs to.
    pub(crate) fn search(&self, text: &str) {
        let mut st = self.state();
        let results = st.launcher.search(text, RESULT_LIMIT);
        let rows: Vec<Value> = results.iter().map(model::result_row).collect();
        st.query = text.to_owned();
        st.results = results;
        drop(st);
        self.sink.patch(
            "launcher",
            json!({ "query": text, "results": rows, "searching": false }),
        );
    }

    pub(crate) fn activate_result(
        self: &Arc<Self>,
        index: i64,
        secondary: bool,
    ) -> Result<(), CallError> {
        let result = usize::try_from(index)
            .ok()
            .and_then(|i| self.state().results.get(i).cloned())
            .ok_or_else(|| CallError::BadArgs(format!("no result {index}")))?;
        let target = result.target;
        let (program, argv, terminal) = match (result.kind, secondary) {
            (ResultKind::App, false) => {
                if !self.activate_app(&target)? {
                    // Focused an open window: still a use of the app.
                    self.state().record_launch(&self.sink, &target);
                }
                return Ok(());
            }
            (ResultKind::App, true) => return self.launch_app(&target),
            (ResultKind::Window, _) => return self.activate_window(&target),
            (ResultKind::Calc, _) => (
                "wl-copy",
                vec!["wl-copy".into(), "--".into(), target],
                false,
            ),
            (ResultKind::Setting, _) => {
                ("lugh-settings", vec!["lugh-settings".into(), target], false)
            }
            (ResultKind::File, false) => ("xdg-open", vec!["xdg-open".into(), target], false),
            (ResultKind::File, true) => {
                let folder = Path::new(&target)
                    .parent()
                    .map_or_else(|| "/".to_owned(), |p| p.to_string_lossy().into_owned());
                ("xdg-open", vec!["xdg-open".into(), folder], false)
            }
            (ResultKind::Command, _) => {
                // Keep the terminal open on the user's shell afterwards.
                let script = format!("{target}; exec \"${{SHELL:-sh}}\"");
                ("sh", vec!["sh".into(), "-c".into(), script], true)
            }
        };
        self.run_tool(program, argv, terminal);
        Ok(())
    }

    /// Starts a helper program in its own scope, if it is installed.
    fn run_tool(self: &Arc<Self>, program: &'static str, argv: Vec<String>, terminal: bool) {
        let me = Arc::clone(self);
        self.ctx.runtime.spawn_blocking(move || {
            if find_program(program).is_none() {
                tracing::info!(program, "not installed; nothing to do");
                return;
            }
            let mut request = LaunchRequest::new(program, argv);
            request.terminal = terminal;
            if let Err(e) = me.apps.launch(&request) {
                tracing::warn!(%e, program, "helper did not start");
            }
        });
    }
}
