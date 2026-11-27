//! Plain data types shared by every adapter: ids, windows, workspaces,
//! outputs and the full snapshot.

use std::fmt;

/// A window handle. For Hyprland this is the client address in its JSON
/// form, `0x` followed by lowercase hex (e.g. `0x55d4a8c3e0f0`).
///
/// This is the `winId` role of the QML `toplevels` model.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
pub struct WindowId(String);

impl WindowId {
    /// Wraps an id as given. Adapters validate ids before using them in
    /// requests, so any string is accepted here.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Normalises a Hyprland address: event lines carry it without the `0x`
    /// prefix (`55d4a8c3e0f0`), JSON with it. Returns `None` for an empty
    /// address or one that is not hexadecimal.
    pub fn from_hyprland(addr: &str) -> Option<Self> {
        let addr = addr.trim();
        let hex = addr
            .strip_prefix("0x")
            .or_else(|| addr.strip_prefix("0X"))
            .unwrap_or(addr);
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(Self(format!("0x{}", hex.to_ascii_lowercase())))
    }

    /// The id as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A workspace id. Hyprland numbers regular workspaces from 1; special
/// (scratchpad) workspaces have negative ids. This is the `wsId` role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, Default)]
pub struct WorkspaceId(pub i64);

impl WorkspaceId {
    /// Whether this is a special (scratchpad) workspace, which the shell does
    /// not show as a workspace dot.
    pub fn is_special(self) -> bool {
        self.0 < 0
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A rectangle in the compositor's global layout coordinates (logical px).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: i32,
    /// Height.
    pub h: i32,
}

impl Rect {
    /// Whether the two rectangles share any area.
    pub fn intersects(&self, other: &Self) -> bool {
        self.w > 0
            && self.h > 0
            && other.w > 0
            && other.h > 0
            && self.x < other.x.saturating_add(other.w)
            && other.x < self.x.saturating_add(self.w)
            && self.y < other.y.saturating_add(other.h)
            && other.y < self.y.saturating_add(self.h)
    }
}

/// A top-level window (`toplevels` model row).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Toplevel {
    /// Window handle (`winId`).
    pub id: WindowId,
    /// Application id: the Wayland `app_id` / X11 class (`appId`). Matches
    /// the desktop-entry id for well-behaved apps.
    pub app_id: String,
    /// Window title (`title`).
    pub title: String,
    /// Workspace the window is on (`workspace`).
    pub workspace: WorkspaceId,
    /// Floating rather than tiled.
    pub floating: bool,
    /// Fullscreen or maximised-fullscreen.
    pub fullscreen: bool,
    /// Client process id, when known. Windows reported by an `openwindow`
    /// event have `None` until the next snapshot.
    pub pid: Option<u32>,
    /// Has keyboard focus (`focused`).
    pub focused: bool,
    /// Asked for attention and has not been focused since.
    pub urgent: bool,
    /// Position and size, when known. Only snapshots carry it: a window
    /// reported by an `openwindow` event has `None` until the next snapshot,
    /// and events never update it.
    pub geometry: Option<Rect>,
}

/// A workspace (`workspaces` model row).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Workspace {
    /// Workspace id (`wsId`).
    pub id: WorkspaceId,
    /// Display name (`name`); Hyprland defaults it to the id.
    pub name: String,
    /// Output (monitor connector name, e.g. `eDP-1`) it lives on; empty when
    /// unknown.
    pub monitor: String,
    /// Number of windows on it.
    pub windows: u32,
    /// Whether it has any window (`occupied`).
    pub occupied: bool,
}

/// An output.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Monitor {
    /// Compositor-specific numeric id.
    pub id: i64,
    /// Connector name (`eDP-1`, `DP-2`).
    pub name: String,
    /// Human-readable description (make, model, serial).
    pub description: String,
    /// Mode width in pixels.
    pub width: u32,
    /// Mode height in pixels.
    pub height: u32,
    /// Position in the global layout.
    pub x: i32,
    /// Position in the global layout.
    pub y: i32,
    /// Output scale.
    pub scale: f64,
    /// `wl_output` transform (0–7); odd values swap width and height.
    pub transform: u8,
    /// Workspace currently shown on it.
    pub active_workspace: WorkspaceId,
    /// Has the keyboard/cursor focus.
    pub focused: bool,
}

impl Monitor {
    /// The area the output covers in the global layout, in logical pixels
    /// (mode size divided by the scale, swapped for 90°/270° transforms).
    pub fn logical_rect(&self) -> Rect {
        let scale = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        };
        #[allow(clippy::cast_possible_truncation)]
        let px = |v: u32| (f64::from(v) / scale).round() as i32;
        let (w, h) = if self.transform % 2 == 1 {
            (px(self.height), px(self.width))
        } else {
            (px(self.width), px(self.height))
        };
        Rect {
            x: self.x,
            y: self.y,
            w,
            h,
        }
    }
}

/// The full window-manager state at one point in time.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct WmSnapshot {
    /// Workspaces, sorted by id.
    pub workspaces: Vec<Workspace>,
    /// Mapped windows, in the compositor's order.
    pub toplevels: Vec<Toplevel>,
    /// Outputs.
    pub monitors: Vec<Monitor>,
    /// Workspace on the focused monitor (`activeWorkspace`).
    pub active_workspace: Option<WorkspaceId>,
    /// Focused window, if any.
    pub focused: Option<WindowId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_id_normalisation() {
        assert_eq!(
            WindowId::from_hyprland("55D4a8c3e0f0").map(|w| w.0),
            Some("0x55d4a8c3e0f0".to_owned())
        );
        assert_eq!(
            WindowId::from_hyprland("0x55d4a8c3e0f0").map(|w| w.0),
            Some("0x55d4a8c3e0f0".to_owned())
        );
        assert_eq!(WindowId::from_hyprland(""), None);
        assert_eq!(WindowId::from_hyprland("0x"), None);
        assert_eq!(WindowId::from_hyprland("zz;reload"), None);
        assert_eq!(WindowId::from_hyprland(","), None);
    }

    #[test]
    fn special_workspaces() {
        assert!(WorkspaceId(-98).is_special());
        assert!(!WorkspaceId(1).is_special());
    }
}
