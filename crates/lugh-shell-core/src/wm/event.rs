//! [`WmEvent`]: what a compositor reports.

use super::{WindowId, WorkspaceId};

/// A compositor event. The variants mirror Hyprland's `.socket2.sock` events
/// (<https://wiki.hypr.land/IPC/>); `v2` variants carry ids where the legacy
/// ones carry names. Hyprland sends both forms, and [`WmState::apply`](super::WmState::apply) is
/// idempotent, so applying both is harmless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WmEvent {
    /// `workspace>>NAME`: the focused monitor switched workspace.
    Workspace {
        /// Workspace name.
        name: String,
    },
    /// `workspacev2>>ID,NAME`.
    WorkspaceV2 {
        /// Workspace id.
        id: WorkspaceId,
        /// Workspace name.
        name: String,
    },
    /// `focusedmon>>MONNAME,WORKSPACENAME`: focus moved to another monitor.
    FocusedMon {
        /// Monitor connector name.
        monitor: String,
        /// Name of the workspace shown on it.
        workspace: String,
    },
    /// `focusedmonv2>>MONNAME,WORKSPACEID`.
    FocusedMonV2 {
        /// Monitor connector name.
        monitor: String,
        /// Id of the workspace shown on it.
        workspace: WorkspaceId,
    },
    /// `activewindow>>CLASS,TITLE` (both empty when nothing is focused).
    ActiveWindow {
        /// Window class.
        class: String,
        /// Window title.
        title: String,
    },
    /// `activewindowv2>>ADDRESS` (`None` when nothing is focused).
    ActiveWindowV2 {
        /// Focused window.
        id: Option<WindowId>,
    },
    /// `openwindow>>ADDRESS,WORKSPACENAME,CLASS,TITLE`.
    OpenWindow {
        /// New window.
        id: WindowId,
        /// Name of its workspace.
        workspace: String,
        /// Window class.
        class: String,
        /// Window title.
        title: String,
    },
    /// `closewindow>>ADDRESS`.
    CloseWindow {
        /// Closed window.
        id: WindowId,
    },
    /// `movewindow>>ADDRESS,WORKSPACENAME`.
    MoveWindow {
        /// Moved window.
        id: WindowId,
        /// Name of the target workspace.
        workspace: String,
    },
    /// `movewindowv2>>ADDRESS,WORKSPACEID,WORKSPACENAME`.
    MoveWindowV2 {
        /// Moved window.
        id: WindowId,
        /// Target workspace id.
        workspace: WorkspaceId,
        /// Target workspace name.
        name: String,
    },
    /// `windowtitle>>ADDRESS`: the title changed (legacy, carries no title).
    WindowTitle {
        /// Window whose title changed.
        id: WindowId,
    },
    /// `windowtitlev2>>ADDRESS,TITLE`.
    WindowTitleV2 {
        /// Window whose title changed.
        id: WindowId,
        /// New title.
        title: String,
    },
    /// `fullscreen>>0|1`: the focused window left or entered fullscreen.
    Fullscreen {
        /// New state.
        on: bool,
    },
    /// `changefloatingmode>>ADDRESS,0|1`.
    ChangeFloatingMode {
        /// Window.
        id: WindowId,
        /// Floating now.
        floating: bool,
    },
    /// `createworkspace>>NAME`.
    CreateWorkspace {
        /// Workspace name.
        name: String,
    },
    /// `createworkspacev2>>ID,NAME`.
    CreateWorkspaceV2 {
        /// Workspace id.
        id: WorkspaceId,
        /// Workspace name.
        name: String,
    },
    /// `destroyworkspace>>NAME`.
    DestroyWorkspace {
        /// Workspace name.
        name: String,
    },
    /// `destroyworkspacev2>>ID,NAME`.
    DestroyWorkspaceV2 {
        /// Workspace id.
        id: WorkspaceId,
        /// Workspace name.
        name: String,
    },
    /// `renameworkspace>>ID,NEWNAME`.
    RenameWorkspace {
        /// Workspace id.
        id: WorkspaceId,
        /// New name.
        name: String,
    },
    /// `moveworkspacev2>>ID,NAME,MONNAME`: a workspace moved to another output.
    MoveWorkspaceV2 {
        /// Workspace id.
        id: WorkspaceId,
        /// Workspace name.
        name: String,
        /// Target monitor.
        monitor: String,
    },
    /// `monitoradded>>NAME` (or `monitoraddedv2>>ID,NAME,DESCRIPTION`).
    MonitorAdded {
        /// Connector name.
        name: String,
    },
    /// `monitorremoved>>NAME` (or `monitorremovedv2>>ID,NAME,DESCRIPTION`).
    MonitorRemoved {
        /// Connector name.
        name: String,
    },
    /// `urgent>>ADDRESS`: the window asks for attention.
    Urgent {
        /// Window.
        id: WindowId,
    },
    /// `configreloaded>>`: the compositor reloaded its configuration.
    ConfigReloaded,
    /// Synthetic: the event connection dropped; the adapter is reconnecting.
    /// Followed by [`WmEvent::Reconnected`] once it is back.
    Disconnected,
    /// Synthetic: the event connection dropped and was re-established; events
    /// may have been missed, so resynchronise.
    Reconnected,
    /// Any other or malformed event, kept for logging.
    Unknown {
        /// Event name (before `>>`).
        name: String,
        /// Raw payload (after `>>`).
        data: String,
    },
}
