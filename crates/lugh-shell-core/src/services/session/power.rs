//! Power actions and logout.

use std::sync::Arc;

use super::Inner;
use super::logind::PowerAction;
use crate::wm::hyprland::HyprlandAdapter;

impl Inner {
    pub(super) fn power(self: &Arc<Self>, action: PowerAction) {
        let inner = Arc::clone(self);
        self.runtime.spawn(async move {
            inner.set_last_error(String::new());
            let result = match inner.logind().await {
                Ok(logind) => logind.power(action).await,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                tracing::error!(?action, %e, "power request failed");
                inner.set_last_error(format!("{}: {}", power_failure(action), reason(&e)));
            }
        });
    }

    pub(super) fn logout(self: &Arc<Self>) {
        let inner = Arc::clone(self);
        self.runtime.spawn(async move {
            inner.set_last_error(String::new());
            // The compositor exiting ends the session: `lugh-session` then
            // stops lugh-session.target and the app scopes.
            let asked = tokio::task::spawn_blocking(|| {
                let adapter = HyprlandAdapter::from_env().map_err(|e| e.to_string())?;
                let reply = adapter
                    .request(HYPRLAND_EXIT)
                    .map_err(|e| e.to_string())?;
                if reply.trim() == "ok" {
                    Ok(())
                } else {
                    Err(format!("Hyprland answered `{}`", reply.trim()))
                }
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let Err(why) = asked else {
                return;
            };
            tracing::warn!(%why, "could not ask the compositor to exit; terminating the session through logind");
            let result = match inner.logind().await {
                Ok(logind) => logind.terminate_session().await,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                tracing::error!(%e, "logout failed");
                inner.set_last_error(format!("Could not log out: {}", reason(&e)));
            }
        });
    }
}

/// Hyprland 0.55 (Lua config): dispatch arguments are Lua expressions
/// (docs/dev/hyprland.md); `hl.dsp.exit()` leaves the compositor cleanly.
const HYPRLAND_EXIT: &str = "dispatch hl.dsp.exit()";

pub(super) fn power_failure(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Reboot => "Could not restart",
        PowerAction::PowerOff => "Could not shut down",
        PowerAction::Suspend => "Could not suspend",
    }
}

/// The human part of a D-Bus error.
pub(super) fn reason(e: &zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(_, Some(text), _) if !text.is_empty() => text.clone(),
        other => other.to_string(),
    }
}
