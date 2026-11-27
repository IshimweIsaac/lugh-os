//! [`Dispatch`]: one dispatcher call in the Lua and hyprlang syntaxes.

use crate::wm::{WindowId, WmError, WorkspaceId};

/// One dispatcher call in both syntaxes (see the module docs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    /// Lua dispatcher expression: `hl.dsp.focus({ workspace = 2 })`.
    pub lua: String,
    /// hyprlang form: `workspace 2`.
    pub legacy: String,
}

impl Dispatch {
    /// Focus a window (switches to its workspace).
    pub fn focus_window(id: &WindowId) -> Result<Self, WmError> {
        let a = address(id)?;
        Ok(Self {
            lua: format!("hl.dsp.focus({{ window = \"{a}\" }})"),
            legacy: format!("focuswindow {a}"),
        })
    }

    /// Raise a window above the other floating windows.
    pub fn raise_window(id: &WindowId) -> Result<Self, WmError> {
        let a = address(id)?;
        Ok(Self {
            lua: format!("hl.dsp.window.alter_zorder({{ mode = \"top\", window = \"{a}\" }})"),
            legacy: format!("alterzorder top,{a}"),
        })
    }

    /// Ask a window to close.
    pub fn close_window(id: &WindowId) -> Result<Self, WmError> {
        let a = address(id)?;
        Ok(Self {
            lua: format!("hl.dsp.window.close({{ window = \"{a}\" }})"),
            legacy: format!("closewindow {a}"),
        })
    }

    /// Show a regular workspace on the focused monitor.
    pub fn workspace(ws: WorkspaceId) -> Result<Self, WmError> {
        let n = regular(ws)?;
        Ok(Self {
            lua: format!("hl.dsp.focus({{ workspace = {n} }})"),
            legacy: format!("workspace {n}"),
        })
    }

    /// Move a window to a regular workspace without following it.
    pub fn move_window(id: &WindowId, ws: WorkspaceId) -> Result<Self, WmError> {
        let (a, n) = (address(id)?, regular(ws)?);
        Ok(Self {
            lua: format!(
                "hl.dsp.window.move({{ workspace = {n}, follow = false, window = \"{a}\" }})"
            ),
            legacy: format!("movetoworkspacesilent {n},{a}"),
        })
    }

    /// Change a window's floating state.
    pub fn float(id: &WindowId, action: FloatAction) -> Result<Self, WmError> {
        let a = address(id)?;
        let (lua, legacy) = match action {
            FloatAction::Toggle => ("toggle", "togglefloating"),
            FloatAction::Float => ("set", "setfloating"),
            FloatAction::Tile => ("unset", "settiled"),
        };
        Ok(Self {
            lua: format!("hl.dsp.window.float({{ action = \"{lua}\", window = \"{a}\" }})"),
            legacy: format!("{legacy} {a}"),
        })
    }
}

/// What [`Dispatch::float`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatAction {
    /// Flip the state.
    Toggle,
    /// Make it float.
    Float,
    /// Make it tiled.
    Tile,
}

/// Address in the form Hyprland's `address:` selector accepts; rejects
/// anything that could smuggle extra arguments or commands.
fn address(id: &WindowId) -> Result<String, WmError> {
    let ok = id
        .as_str()
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    if ok {
        Ok(format!("address:{}", id.as_str()))
    } else {
        Err(WmError::InvalidArgument(format!(
            "not a Hyprland window address: {:?}",
            id.as_str()
        )))
    }
}

fn regular(ws: WorkspaceId) -> Result<i64, WmError> {
    if ws.0 >= 1 {
        Ok(ws.0)
    } else {
        Err(WmError::InvalidArgument(format!(
            "workspace {ws} is not a regular workspace"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_validated() {
        assert_eq!(address(&WindowId::new("0x55aa")).unwrap(), "address:0x55aa");
        for bad in ["55aa", "0x", "0x55aa;reload", "0x55 aa", ""] {
            assert!(address(&WindowId::new(bad)).is_err(), "{bad}");
        }
        assert!(regular(WorkspaceId(0)).is_err());
        assert!(regular(WorkspaceId(-98)).is_err());
        assert_eq!(regular(WorkspaceId(3)).unwrap(), 3);
    }

    #[test]
    fn dispatch_forms() {
        let w = WindowId::new("0x55aa");
        let d = Dispatch::focus_window(&w).unwrap();
        assert_eq!(d.lua, r#"hl.dsp.focus({ window = "address:0x55aa" })"#);
        assert_eq!(d.legacy, "focuswindow address:0x55aa");
        let d = Dispatch::move_window(&w, WorkspaceId(3)).unwrap();
        assert_eq!(
            d.lua,
            r#"hl.dsp.window.move({ workspace = 3, follow = false, window = "address:0x55aa" })"#
        );
        assert_eq!(d.legacy, "movetoworkspacesilent 3,address:0x55aa");
        assert_eq!(
            Dispatch::workspace(WorkspaceId(2)).unwrap().lua,
            "hl.dsp.focus({ workspace = 2 })"
        );
        assert_eq!(
            Dispatch::float(&w, FloatAction::Tile).unwrap().lua,
            r#"hl.dsp.window.float({ action = "unset", window = "address:0x55aa" })"#
        );
        assert_eq!(
            Dispatch::close_window(&w).unwrap().lua,
            r#"hl.dsp.window.close({ window = "address:0x55aa" })"#
        );
        assert!(Dispatch::close_window(&WindowId::new("0x1\"})--")).is_err());
        assert!(Dispatch::workspace(WorkspaceId(-98)).is_err());
    }
}
