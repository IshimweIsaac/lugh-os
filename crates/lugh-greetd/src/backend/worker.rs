//! The worker thread: owns the greetd connection and runs the UI's commands.

use std::collections::HashMap;
use std::fs;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use zeroize::Zeroizing;

use super::config::demo_users;
use super::{DEMO_PASSWORD, Event, Initial, Options};
use crate::fake::{FakeConfig, FakeGreetd};
use crate::ipc::{Client, IpcError, Login, Notice, Step};
use crate::power::{self, Action};
use crate::sessions::{self, Session};
use crate::state::State;

/// Above this many users the UI shows a username field, so failures must not
/// say whether the account exists.
const MAX_LISTED_USERS: usize = 10;

const MSG_WRONG_PASSWORD: &str = "Wrong password. Try again.";
const MSG_WRONG_USER_OR_PASSWORD: &str = "Wrong username or password. Try again.";
const MSG_UNAVAILABLE: &str = "Sign-in isn't available right now. Try again in a moment.";
const MSG_NO_LOGIN: &str = "No login in progress.";
const MSG_START_FAILED: &str = "Couldn't start the session. Try again.";
const MSG_POWER_REFUSED: &str = "The computer refused that power action.";
const MSG_DEMO_POWER: &str = "Demo mode: power actions are turned off.";

pub(super) enum Command {
    Create(String),
    Respond(Zeroizing<String>),
    Cancel,
    Start(String),
    Power(Action),
}

/// Starts the worker thread; it reads `inbox` until the [`Backend`] is gone.
///
/// [`Backend`]: super::Backend
pub(super) fn spawn(
    options: Options,
    initial: &Initial,
    inbox: Receiver<Command>,
    emit: impl Fn(Event) + Send + 'static,
) {
    let worker = Worker {
        listed: !initial.hide_users && initial.users.len() <= MAX_LISTED_USERS,
        users: initial.users.iter().map(|u| u.user_name.clone()).collect(),
        sessions: initial.sessions.clone(),
        options,
        login: None,
        session_user: String::new(),
        demo_greetd: None,
        emit: Box::new(emit),
    };
    let spawned = thread::Builder::new()
        .name("greetd-worker".into())
        .spawn(move || worker.run(&inbox));
    if let Err(err) = spawned {
        tracing::error!(%err, "could not start the greetd worker");
    }
}

struct Worker {
    options: Options,
    users: Vec<String>,
    listed: bool,
    sessions: Vec<Session>,
    login: Option<Login<UnixStream>>,
    session_user: String,
    demo_greetd: Option<(FakeGreetd, PathBuf)>,
    emit: Box<dyn Fn(Event) + Send>,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Command>) {
        let (can_reboot, can_power_off) = if self.options.demo {
            (true, true)
        } else {
            (power::can(Action::Reboot), power::can(Action::PowerOff))
        };
        (self.emit)(Event::Power {
            can_reboot,
            can_power_off,
        });
        while let Ok(command) = inbox.recv() {
            match command {
                Command::Create(user) => self.create(user),
                Command::Respond(answer) => self.respond(answer),
                Command::Cancel => self.cancel(),
                Command::Start(exec) => self.start(&exec),
                Command::Power(action) => self.power(action),
            }
        }
        // The UI is gone: do not leave a half-open session behind.
        self.cancel();
    }

    fn set_state(&self, authenticating: bool, last_user: Option<String>) {
        (self.emit)(Event::State {
            authenticating,
            session_user: self.session_user.clone(),
            last_user,
        });
    }

    fn reset(&mut self) {
        self.session_user.clear();
        self.set_state(false, None);
    }

    fn error(&self, message: &str) {
        (self.emit)(Event::ErrorOccurred {
            message: message.to_owned(),
        });
    }

    fn socket(&mut self) -> Result<PathBuf, IpcError> {
        if !self.options.demo {
            return self
                .options
                .socket
                .clone()
                .ok_or(IpcError::State("GREETD_SOCK is not set"));
        }
        if let Some((_, path)) = &self.demo_greetd {
            return Ok(path.clone());
        }
        let path =
            std::env::temp_dir().join(format!("lugh-greeter-demo-{}.sock", std::process::id()));
        let config = FakeConfig {
            users: demo_users()
                .into_iter()
                .map(|u| (u.user_name, DEMO_PASSWORD.to_owned()))
                .collect::<HashMap<_, _>>(),
            delay: Duration::from_millis(500),
            ..FakeConfig::default()
        };
        let fake = FakeGreetd::spawn(&path, config)?;
        self.demo_greetd = Some((fake, path.clone()));
        Ok(path)
    }

    fn connect(&mut self) -> Result<&mut Login<UnixStream>, IpcError> {
        let login = match self.login.take() {
            Some(login) => login,
            None => {
                let socket = self.socket()?;
                Login::new(Client::connect(&socket, self.options.timeouts)?)
            }
        };
        Ok(self.login.insert(login))
    }

    fn notice(emit: &dyn Fn(Event)) -> impl FnMut(Notice) + '_ {
        move |notice| emit(Event::InfoMessage { text: notice.text })
    }

    fn create(&mut self, user: String) {
        self.session_user = user.clone();
        self.set_state(true, None);
        let step = match self.connect() {
            Ok(_) => self.with_login(|login, notice| login.create_session(&user, notice)),
            Err(err) => Err(err),
        };
        self.after(step);
    }

    fn respond(&mut self, answer: Zeroizing<String>) {
        if !self.login.as_ref().is_some_and(Login::is_prompting) {
            self.error(MSG_NO_LOGIN);
            return;
        }
        let step = self.with_login(|login, notice| login.respond(answer, notice));
        self.after(step);
    }

    /// Runs `f` on the open login, forwarding PAM notices as events.
    fn with_login(
        &mut self,
        f: impl FnOnce(&mut Login<UnixStream>, &mut dyn FnMut(Notice)) -> Result<Step, IpcError>,
    ) -> Result<Step, IpcError> {
        let Some(login) = self.login.as_mut() else {
            return Err(IpcError::State("not connected"));
        };
        let mut notice = Self::notice(&*self.emit);
        f(login, &mut notice)
    }

    fn after(&mut self, step: Result<Step, IpcError>) {
        match step {
            Ok(Step::Prompt { secret, text }) => {
                (self.emit)(Event::PromptRequested { secret, text });
            }
            Ok(Step::Authenticated) => {
                self.set_state(false, Some(self.session_user.clone()));
                (self.emit)(Event::AuthSucceeded);
            }
            Ok(Step::Failed { auth, description }) => {
                // PAM's text can tell an attacker more than the UI should.
                tracing::info!(auth, %description, "greetd refused the login");
                let listed = self.listed && self.users.contains(&self.session_user);
                self.reset();
                if auth {
                    (self.emit)(Event::AuthFailed {
                        message: if listed {
                            MSG_WRONG_PASSWORD.to_owned()
                        } else {
                            MSG_WRONG_USER_OR_PASSWORD.to_owned()
                        },
                    });
                } else {
                    self.error(MSG_UNAVAILABLE);
                }
            }
            Err(err) => self.fail(&err, MSG_UNAVAILABLE),
        }
    }

    fn fail(&mut self, err: &IpcError, message: &str) {
        tracing::warn!(%err, "greetd conversation failed");
        if err.is_fatal() {
            // The stream may be out of step: start over with a new connection.
            self.login = None;
        }
        self.reset();
        self.error(message);
    }

    fn cancel(&mut self) {
        if let Some(login) = self.login.as_mut()
            && let Err(err) = login.cancel()
        {
            tracing::warn!(%err, "cancel_session failed");
            self.login = None;
        }
        if !self.session_user.is_empty() {
            self.reset();
        }
    }

    fn start(&mut self, exec: &str) {
        let Some(login) = self.login.as_mut().filter(|l| l.is_authenticated()) else {
            self.error(MSG_NO_LOGIN);
            return;
        };
        let session = self.sessions.iter().find(|s| s.exec == exec);
        let cmd = sessions::split_exec(exec);
        if cmd.is_empty() {
            self.error(MSG_START_FAILED);
            return;
        }
        let mut env = vec!["XDG_SESSION_TYPE=wayland".to_owned()];
        if let Some(session) = session {
            env.push(format!("XDG_SESSION_DESKTOP={}", session.id));
            if !session.desktop_names.is_empty() {
                env.push(format!(
                    "XDG_CURRENT_DESKTOP={}",
                    session.desktop_names.join(":")
                ));
            }
        }
        match login.start_session(cmd, env) {
            Ok(()) => {
                if !self.options.demo {
                    let state = State {
                        last_user: self.session_user.clone(),
                        last_session: session.map(|s| s.id.clone()).unwrap_or_default(),
                    };
                    if let Err(err) = state.save(&self.options.paths.state_dir.join("state.json")) {
                        tracing::warn!(%err, "could not save the greeter state");
                    }
                }
                (self.emit)(Event::SessionStarted);
            }
            Err(err) => self.fail(&err, MSG_START_FAILED),
        }
    }

    fn power(&self, action: Action) {
        if self.options.demo {
            self.error(MSG_DEMO_POWER);
        } else if let Err(err) = power::run(action) {
            tracing::warn!(%err, ?action, "power action failed");
            self.error(MSG_POWER_REFUSED);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some((_, path)) = &self.demo_greetd {
            let _ = fs::remove_file(path);
        }
    }
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("session_user", &self.session_user)
            .finish_non_exhaustive()
    }
}
