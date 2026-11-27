//! The greeter's worker: one thread that owns the greetd connection, takes
//! the UI's calls and reports back with [`Event`]s.
//!
//! The UI bridge (`ui/greeter`) forwards `call(method, arg)` from QML and
//! turns every event into JSON for the QML adapter, which presents the
//! `greetdBackend` contract of `ui/greeter/README.md`.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use serde::Serialize;
use zeroize::Zeroizing;

use crate::ipc::Timeouts;
use crate::power::Action;
use crate::sessions::{self, DEFAULT_SESSION, Session};
use crate::state::State;
use crate::users::{self, UserEntry};

mod config;
mod worker;

pub use config::{GreeterConfig, parse_layouts};
use config::{demo_users, host_name, wallpaper};
use worker::Command;

/// Password of every demo user.
pub const DEMO_PASSWORD: &str = "lugh";

/// Files and directories the backend reads and writes.
#[derive(Debug, Clone)]
pub struct Paths {
    /// `/etc/passwd`.
    pub passwd: PathBuf,
    /// `/etc/login.defs`.
    pub login_defs: PathBuf,
    /// `/var/lib/AccountsService/icons`.
    pub icons_dir: PathBuf,
    /// `/usr/share/wayland-sessions`.
    pub sessions_dir: PathBuf,
    /// `/var/lib/lugh-greeter` (state file, wallpaper copy).
    pub state_dir: PathBuf,
    /// `/etc/lugh/greeter.toml`.
    pub config_file: PathBuf,
    /// `/etc/default/keyboard`.
    pub keyboard_file: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            passwd: "/etc/passwd".into(),
            login_defs: "/etc/login.defs".into(),
            icons_dir: "/var/lib/AccountsService/icons".into(),
            sessions_dir: "/usr/share/wayland-sessions".into(),
            state_dir: "/var/lib/lugh-greeter".into(),
            config_file: "/etc/lugh/greeter.toml".into(),
            keyboard_file: "/etc/default/keyboard".into(),
        }
    }
}

/// How to start the backend.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// greetd's socket (`$GREETD_SOCK`). Ignored in demo mode.
    pub socket: Option<PathBuf>,
    /// Fake users and a built-in fake greetd; password [`DEMO_PASSWORD`].
    pub demo: bool,
    /// Where things live.
    pub paths: Paths,
    /// Socket timeouts.
    pub timeouts: Timeouts,
    /// `$XKB_DEFAULT_LAYOUT`, if set.
    pub xkb_layout: Option<String>,
}

/// Everything the UI needs when it starts.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Initial {
    /// Accounts to list.
    pub users: Vec<UserEntry>,
    /// Admin asked for a username field.
    pub hide_users: bool,
    /// User to preselect, `""` for the first.
    pub last_user: String,
    /// Installed sessions (never empty).
    pub sessions: Vec<Session>,
    /// Session id to preselect.
    pub last_session: String,
    /// Machine name.
    pub host_name: String,
    /// File URL of the greeter's wallpaper copy, `""` for the default.
    pub wallpaper: String,
    /// XKB layouts.
    pub layouts: Vec<String>,
    /// Active layout (the first: cage has no runtime switch).
    pub layout: String,
    /// Demo mode.
    pub demo: bool,
}

/// Something the UI must hear about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    /// `authenticating` / `sessionUser` / `lastUser` changed. Always sent
    /// before the signal-like event it belongs to.
    State {
        /// A login attempt is running.
        authenticating: bool,
        /// User of the open greetd session, `""` when none.
        session_user: String,
        /// Set after a successful authentication.
        #[serde(skip_serializing_if = "Option::is_none")]
        last_user: Option<String>,
    },
    /// logind's answers arrived.
    Power {
        /// `CanReboot` is `yes`.
        can_reboot: bool,
        /// `CanPowerOff` is `yes`.
        can_power_off: bool,
    },
    /// greetd asks for input.
    PromptRequested {
        /// Hide the input.
        secret: bool,
        /// The prompt.
        text: String,
    },
    /// PAM chatter to show.
    InfoMessage {
        /// The text.
        text: String,
    },
    /// Authentication worked; `startSession` may be called.
    AuthSucceeded,
    /// Wrong credentials; the greetd session is already cancelled.
    AuthFailed {
        /// Plain-language message.
        message: String,
    },
    /// greetd accepted `start_session`: the greeter must exit now.
    SessionStarted,
    /// IPC failure or refused power action.
    ErrorOccurred {
        /// Plain-language message.
        message: String,
    },
}

/// Handle to the worker thread.
#[derive(Debug)]
pub struct Backend {
    commands: Sender<Command>,
    initial: Initial,
}

impl Backend {
    /// Reads users, sessions and state, then starts the worker. `emit` is
    /// called on the worker thread for every [`Event`].
    pub fn start(options: Options, emit: impl Fn(Event) + Send + 'static) -> Self {
        let paths = &options.paths;
        let config = fs::read_to_string(&paths.config_file)
            .map(|text| GreeterConfig::parse(&text))
            .unwrap_or_default();
        let users = if options.demo {
            demo_users()
        } else {
            users::load(&paths.passwd, &paths.login_defs, &paths.icons_dir)
        };
        let mut sessions = sessions::load(&paths.sessions_dir);
        if sessions.is_empty() {
            // Never leave the user without a way in.
            sessions.push(Session {
                id: DEFAULT_SESSION.to_owned(),
                name: "Lugh".to_owned(),
                comment: "The Lugh desktop".to_owned(),
                exec: "lugh-session".to_owned(),
                desktop_names: vec!["Lugh".to_owned()],
            });
        }
        let state = State::load(&paths.state_dir.join("state.json"));
        let last_user = if config.hide_users || users.iter().any(|u| u.user_name == state.last_user)
        {
            state.last_user
        } else {
            String::new()
        };
        let last_session = sessions
            .iter()
            .find(|s| s.id == state.last_session)
            .or(sessions.first())
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let layouts = parse_layouts(
            options.xkb_layout.as_deref(),
            fs::read_to_string(&paths.keyboard_file).ok().as_deref(),
        );
        let initial = Initial {
            hide_users: config.hide_users,
            last_user,
            last_session,
            host_name: host_name(),
            wallpaper: wallpaper(&paths.state_dir),
            layout: layouts.first().cloned().unwrap_or_default(),
            layouts,
            demo: options.demo,
            users,
            sessions,
        };

        let (commands, inbox) = mpsc::channel();
        worker::spawn(options, &initial, inbox, emit);
        Self { commands, initial }
    }

    /// The start-up state.
    #[must_use]
    pub fn initial(&self) -> &Initial {
        &self.initial
    }

    /// The start-up state as JSON, for the QML adapter.
    #[must_use]
    pub fn initial_json(&self) -> String {
        serde_json::to_string(&self.initial).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Runs a contract function: `createSession(user)`, `respond(text)`,
    /// `cancelSession()`, `startSession(exec)`, `reboot()`, `powerOff()`.
    /// Returns false for an unknown method. Results arrive as events.
    pub fn call(&self, method: &str, arg: String) -> bool {
        let command = match method {
            "createSession" => Command::Create(arg),
            "respond" => Command::Respond(Zeroizing::new(arg)),
            "cancelSession" => Command::Cancel,
            "startSession" => Command::Start(arg),
            "reboot" => Command::Power(Action::Reboot),
            "powerOff" => Command::Power(Action::PowerOff),
            _ => return false,
        };
        self.commands.send(command).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_camel_case_json() {
        let json = |e: &Event| serde_json::to_string(e).unwrap();
        assert_eq!(
            json(&Event::PromptRequested {
                secret: true,
                text: "Password:".into()
            }),
            r#"{"event":"promptRequested","secret":true,"text":"Password:"}"#
        );
        assert_eq!(
            json(&Event::State {
                authenticating: false,
                session_user: "a".into(),
                last_user: None
            }),
            r#"{"event":"state","authenticating":false,"sessionUser":"a"}"#
        );
        assert_eq!(
            json(&Event::Power {
                can_reboot: true,
                can_power_off: false
            }),
            r#"{"event":"power","canReboot":true,"canPowerOff":false}"#
        );
        assert_eq!(
            json(&Event::SessionStarted),
            r#"{"event":"sessionStarted"}"#
        );
    }
}
