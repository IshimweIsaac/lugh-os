//! Starting apps, each in its own systemd scope (ADR-015).
//!
//! 1. [`exec_to_argv`] turns a desktop entry's `Exec` value into an argument
//!    vector (Desktop Entry spec §The Exec key: quoting and field codes).
//! 2. [`AppLauncher::launch`] spawns it detached in its own process group,
//!    then asks the user's systemd to adopt the process into a transient
//!    `app-lugh-<appid>-<random>.scope` ([`scope_unit_name`]) in `app.slice`
//!    through `org.freedesktop.systemd1.Manager.StartTransientUnit`. The
//!    scope gives Lugh Tasks exact per-app grouping and Shield per-app limits.
//!
//! When the session bus or systemd is unavailable the app keeps running
//! outside a scope and a warning is logged: launching never fails for that.
//!
//! Known limit: a process that forks before it is moved into its scope
//! leaves those children in the shell's cgroup (the same race every
//! desktop that adopts PIDs after spawning has).

mod exec;
mod scope;
#[cfg(test)]
mod tests;

pub use exec::{exec_to_argv, file_url_to_path};
pub use scope::{
    NoScopes, SCOPE_PREFIX, ScopeManager, SystemdScopes, UNIT_NAME_MAX, escape_unit_component,
    scope_unit_name,
};

use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

/// Terminal emulators tried, in order, after `$TERMINAL`.
pub const FALLBACK_TERMINALS: &[&str] = &["foot", "x-terminal-emulator"];

/// Errors from building a command line or starting an app.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    /// The `Exec` value cannot be parsed.
    #[error("invalid Exec value {exec:?}: {reason}")]
    InvalidExec {
        /// The value.
        exec: String,
        /// What is wrong with it.
        reason: &'static str,
    },

    /// Nothing to run.
    #[error("empty command line")]
    EmptyCommand,

    /// `Terminal=true` but no terminal emulator is installed.
    #[error("no terminal emulator found ($TERMINAL, foot, x-terminal-emulator)")]
    NoTerminal,

    /// The process could not be started.
    #[error("cannot start {program}: {source}")]
    Spawn {
        /// Program name.
        program: String,
        /// Underlying error.
        #[source]
        source: io::Error,
    },
}

/// Errors from creating a scope. [`AppLauncher::launch`] only logs these.
#[derive(Debug, thiserror::Error)]
pub enum ScopeError {
    /// The session bus or systemd refused or failed the call.
    #[error("StartTransientUnit failed: {0}")]
    Bus(#[from] zbus::Error),
}

/// Finds an executable: a name with a `/` is checked as is, others are
/// looked up in `$PATH`.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let executable = |p: &Path| {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        let p = PathBuf::from(name);
        return executable(&p).then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| executable(p))
}

/// Wraps `argv` in a terminal emulator: `$TERMINAL` (which may carry its own
/// options), then [`FALLBACK_TERMINALS`]. foot, footclient and kitty take
/// the command directly; others get `-e` (the `x-terminal-emulator`
/// convention).
pub fn terminal_argv(
    argv: &[String],
    terminal_env: Option<&str>,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Vec<String>, LaunchError> {
    let from_env = terminal_env
        .map(|t| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .filter(|words| !words.is_empty());
    let candidates = from_env
        .into_iter()
        .chain(FALLBACK_TERMINALS.iter().map(|t| vec![(*t).to_owned()]));
    for mut term in candidates {
        let Some(program) = term.first() else {
            continue;
        };
        if find(program).is_none() {
            continue;
        }
        let base = Path::new(program)
            .file_name()
            .map(|b| b.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !matches!(base.as_str(), "foot" | "footclient" | "kitty") {
            term.push("-e".to_owned());
        }
        term.extend(argv.iter().cloned());
        return Ok(term);
    }
    Err(LaunchError::NoTerminal)
}

/// What to start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchRequest {
    /// Desktop-entry id without `.desktop` (`org.codeberg.dnkl.foot`); names
    /// the scope.
    pub app_id: String,
    /// Argument vector, usually from [`exec_to_argv`].
    pub exec: Vec<String>,
    /// `Terminal=true`: run inside the default terminal emulator.
    pub terminal: bool,
    /// Working directory (`Path=`); the home directory when `None`.
    pub working_dir: Option<PathBuf>,
    /// Extra environment variables.
    pub env: Vec<(String, String)>,
    /// Scope description (the app's display name); defaults to the app id.
    pub description: Option<String>,
}

impl LaunchRequest {
    /// A request with no terminal, working directory or extra environment.
    pub fn new(app_id: impl Into<String>, exec: Vec<String>) -> Self {
        Self {
            app_id: app_id.into(),
            exec,
            ..Self::default()
        }
    }
}

/// A started app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchHandle {
    /// Process id of the started program (the terminal for `Terminal=true`).
    pub pid: u32,
    /// Scope unit name.
    pub unit: String,
    /// Whether the scope was created. `false` when systemd was unreachable;
    /// the app runs anyway.
    pub scoped: bool,
}

/// Starts apps in scopes through a [`ScopeManager`].
#[derive(Debug, Default)]
pub struct AppLauncher<S: ScopeManager = SystemdScopes> {
    scopes: S,
}

impl AppLauncher<SystemdScopes> {
    /// A launcher using the user's systemd.
    pub fn new() -> Self {
        Self::with_scopes(SystemdScopes::new())
    }
}

impl<S: ScopeManager> AppLauncher<S> {
    /// A launcher using `scopes`.
    pub fn with_scopes(scopes: S) -> Self {
        Self { scopes }
    }

    /// Spawns the app detached (own process group, stdin from `/dev/null`,
    /// reaped by a small background thread) and moves it into a new scope.
    /// Fails only when the process cannot be started.
    pub fn launch(&self, req: &LaunchRequest) -> Result<LaunchHandle, LaunchError> {
        let argv = if req.terminal {
            let term = std::env::var("TERMINAL").ok();
            terminal_argv(&req.exec, term.as_deref(), find_program)?
        } else {
            req.exec.clone()
        };
        let (program, args) = argv.split_first().ok_or(LaunchError::EmptyCommand)?;

        let mut cmd = Command::new(program);
        cmd.args(args).stdin(Stdio::null()).process_group(0);
        match &req.working_dir {
            Some(dir) if dir.is_dir() => {
                cmd.current_dir(dir);
            }
            other => {
                if let Some(dir) = other {
                    tracing::warn!(dir = %dir.display(), app = %req.app_id, "working directory missing, using home");
                }
                if let Some(home) = std::env::var_os("HOME") {
                    cmd.current_dir(home);
                }
            }
        }
        cmd.envs(req.env.iter().map(|(k, v)| (k, v)));

        let child = cmd.spawn().map_err(|source| LaunchError::Spawn {
            program: program.clone(),
            source,
        })?;
        let pid = child.id();
        reap(child);

        let unit = scope_unit_name(&req.app_id);
        let description = req.description.as_deref().unwrap_or(&req.app_id);
        let scoped = match self.scopes.start_scope(&unit, pid, description) {
            Ok(()) => {
                tracing::debug!(%unit, pid, "app started in its scope");
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, %unit, pid, app = %req.app_id, "app runs without its own scope");
                false
            }
        };
        Ok(LaunchHandle { pid, unit, scoped })
    }
}

/// Waits for the child in the background so it never lingers as a zombie.
fn reap(mut child: Child) {
    let spawned = std::thread::Builder::new()
        .name("lugh-reap".into())
        .stack_size(64 * 1024)
        .spawn(move || {
            let _ = child.wait();
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "cannot start a reaper thread; the app may linger as a zombie when it exits");
    }
}

/// Launches with a process-wide [`AppLauncher`] on the user's systemd.
pub fn launch(req: &LaunchRequest) -> Result<LaunchHandle, LaunchError> {
    static LAUNCHER: OnceLock<AppLauncher> = OnceLock::new();
    LAUNCHER.get_or_init(AppLauncher::new).launch(req)
}
