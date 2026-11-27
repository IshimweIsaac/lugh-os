//! Window-manager backend: the [`CompositorAdapter`] trait and its types.
//!
//! The shell never talks to a compositor directly. It holds a
//! `Box<dyn CompositorAdapter>` (docs/specs/shell.md §Window-manager backend
//! contract) and drives the QML models in `Services.qml` (`wm.workspaces`,
//! `wm.toplevels`, `wm.activeWorkspace`, `wm.focused*`) from it:
//!
//! 1. [`CompositorAdapter::subscribe`] first, so no event is lost,
//! 2. then [`CompositorAdapter::snapshot`] into a [`WmState`] ([`WmState::reset`]
//!    yields the initial model contents as [`WmChange`]s),
//! 3. then, for every [`WmEvent`] from the [`EventStream`],
//!    [`WmState::apply`] returns the minimal list of [`WmChange`]s to forward to
//!    the models. When [`WmState::take_resync`] says so (configuration reload,
//!    monitor hot-plug, reconnect, an event that referenced an unknown
//!    workspace), take a fresh snapshot and [`WmState::reset`] again: the diff
//!    is still minimal.
//!
//! The API is synchronous: requests are short Unix-socket round trips, and
//! events arrive on a channel fed by a reader thread. No async runtime needed.
//!
//! Phases 1–4 use [`hyprland::HyprlandAdapter`] (ADR-012). Phase 5 swaps in a
//! `lugh-shell-v1` client implementing the same trait.

mod event;
pub mod hyprland;
mod state;
mod stream;
mod types;

use std::fmt;

pub use event::WmEvent;
pub use state::{WmChange, WmState};
pub use stream::EventStream;
pub use types::{Monitor, Rect, Toplevel, WindowId, WmSnapshot, Workspace, WorkspaceId};

/// Errors from a [`CompositorAdapter`].
#[derive(Debug, thiserror::Error)]
pub enum WmError {
    /// The compositor is not running or its IPC endpoint cannot be found.
    #[error("compositor not available: {0}")]
    Unavailable(String),

    /// Socket I/O failed.
    #[error("{context}: {source}")]
    Io {
        /// What was being done.
        context: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },

    /// The compositor answered with something that is not the expected JSON.
    #[error("unexpected reply to {request}: {source}")]
    Json {
        /// The request.
        request: String,
        /// Parse error.
        #[source]
        source: serde_json::Error,
    },

    /// The compositor refused a request.
    #[error("compositor rejected {request:?}: {reply}")]
    Rejected {
        /// The request.
        request: String,
        /// Its reply.
        reply: String,
    },

    /// An argument cannot be sent to the compositor (e.g. a malformed window id).
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
}

/// A window-manager backend.
///
/// Every method is a short blocking round trip; call them from a worker
/// thread or accept a few hundred microseconds on the GUI thread. Methods
/// take `&self`, and implementations are `Send + Sync`.
pub trait CompositorAdapter: Send + Sync + fmt::Debug {
    /// Reads the complete current state.
    fn snapshot(&self) -> Result<WmSnapshot, WmError>;

    /// Starts receiving events. Each call opens an independent stream.
    /// Subscribe before taking the first snapshot so no change is lost.
    fn subscribe(&self) -> Result<EventStream, WmError>;

    /// Focuses a window, switching to its workspace if needed.
    fn activate(&self, id: &WindowId) -> Result<(), WmError>;

    /// Asks a window to close (like its close button).
    fn close(&self, id: &WindowId) -> Result<(), WmError>;

    /// Shows a workspace on the focused monitor, creating it if needed.
    fn switch_workspace(&self, ws: WorkspaceId) -> Result<(), WmError>;

    /// Moves a window to a workspace without following it.
    fn move_to_workspace(&self, id: &WindowId, ws: WorkspaceId) -> Result<(), WmError>;

    /// Toggles one window between floating and tiled.
    fn toggle_floating(&self, id: &WindowId) -> Result<(), WmError>;

    /// Toggles a workspace between tiling and floating (Super+T, Lugh mode is
    /// floating by default): if any window on it floats, every window is
    /// tiled; otherwise every window floats. Returns `true` when the
    /// workspace is now tiled.
    fn toggle_workspace_tiling(&self, ws: WorkspaceId) -> Result<bool, WmError>;

    /// Reloads the compositor configuration (after `apply_mode` rewrote it).
    fn reload(&self) -> Result<(), WmError>;
}
