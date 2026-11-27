//! The whole backend ([`Backend`]) against a fake greetd on a temporary
//! Unix socket.

#![allow(clippy::unwrap_used)] // test helpers sit outside #[test] functions

mod common;

use std::fs;
use std::sync::mpsc::{self, Receiver};

use common::{WAIT, config};
use lugh_greetd::backend::{Backend, Event, Options, Paths};
use lugh_greetd::fake::{FakeConfig, FakeGreetd, Seen};
use lugh_greetd::state::State;

struct Fixture {
    _dir: tempfile::TempDir,
    greetd: FakeGreetd,
    backend: Backend,
    events: Receiver<Event>,
    paths: Paths,
}

fn fixture(cfg: FakeConfig) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("passwd"),
        "root:x:0:0:root:/root:/bin/bash\n\
         amara:x:1000:1000:Amara Nkusi,,,:/home/amara:/bin/bash\n\
         otp:x:1001:1001:Otp User:/home/otp:/bin/bash\n",
    )
    .unwrap();
    fs::create_dir(root.join("sessions")).unwrap();
    fs::write(
        root.join("sessions/lugh.desktop"),
        "[Desktop Entry]\nName=Lugh\nExec=lugh-session --flag\nDesktopNames=Lugh\n",
    )
    .unwrap();
    let paths = Paths {
        passwd: root.join("passwd"),
        login_defs: root.join("login.defs"),
        icons_dir: root.join("icons"),
        sessions_dir: root.join("sessions"),
        state_dir: root.join("state"),
        config_file: root.join("greeter.toml"),
        keyboard_file: root.join("keyboard"),
    };
    let socket = root.join("greetd.sock");
    let greetd = FakeGreetd::spawn(&socket, cfg).unwrap();
    let (tx, events) = mpsc::channel();
    let backend = Backend::start(
        Options {
            socket: Some(socket),
            paths: paths.clone(),
            xkb_layout: Some("us,fr".into()),
            ..Options::default()
        },
        move |event| {
            let _ = tx.send(event);
        },
    );
    Fixture {
        _dir: dir,
        greetd,
        backend,
        events,
        paths,
    }
}

/// Next event that is not a state/power update.
fn next_signal(events: &Receiver<Event>) -> Event {
    loop {
        match events.recv_timeout(WAIT).unwrap() {
            Event::State { .. } | Event::Power { .. } => {}
            other => return other,
        }
    }
}

impl Fixture {
    /// Next event that is not a state/power update.
    fn signal(&self) -> Event {
        next_signal(&self.events)
    }
    fn call(&self, method: &str, arg: &str) {
        assert!(self.backend.call(method, arg.to_owned()));
    }
}

fn prompt_event() -> Event {
    Event::PromptRequested {
        secret: true,
        text: "Password:".into(),
    }
}

#[test]
fn backend_full_login_saves_state() {
    let f = fixture(config());
    let initial = f.backend.initial();
    assert_eq!(initial.users.len(), 2);
    assert_eq!(initial.users[0].real_name, "Amara Nkusi");
    assert_eq!(initial.sessions[0].exec, "lugh-session --flag");
    assert_eq!(initial.last_session, "lugh");
    assert_eq!(initial.layouts, ["us", "fr"]);
    let json: serde_json::Value = serde_json::from_str(&f.backend.initial_json()).unwrap();
    assert_eq!(json["users"][0]["userName"], "amara");
    assert_eq!(json["hideUsers"], false);

    assert!(matches!(
        f.events.recv_timeout(WAIT).unwrap(),
        Event::Power { .. }
    ));
    f.call("createSession", "amara");
    assert_eq!(
        f.events.recv_timeout(WAIT).unwrap(),
        Event::State {
            authenticating: true,
            session_user: "amara".into(),
            last_user: None
        }
    );
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "s3cret");
    assert_eq!(
        f.events.recv_timeout(WAIT).unwrap(),
        Event::State {
            authenticating: false,
            session_user: "amara".into(),
            last_user: Some("amara".into())
        }
    );
    assert_eq!(f.signal(), Event::AuthSucceeded);
    f.call("startSession", "lugh-session --flag");
    assert_eq!(f.signal(), Event::SessionStarted);

    assert!(f.greetd.drain().contains(&Seen::Started {
        user: "amara".into(),
        cmd: vec!["lugh-session".into(), "--flag".into()],
        env: vec![
            "XDG_SESSION_TYPE=wayland".into(),
            "XDG_SESSION_DESKTOP=lugh".into(),
            "XDG_CURRENT_DESKTOP=Lugh".into()
        ],
    }));
    assert_eq!(
        State::load(&f.paths.state_dir.join("state.json")),
        State {
            last_user: "amara".into(),
            last_session: "lugh".into()
        }
    );
    assert!(!f.backend.call("nope", String::new()));
}

#[test]
fn backend_wrong_password_then_right() {
    let f = fixture(config());
    f.call("createSession", "amara");
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "wrong");
    assert_eq!(
        f.signal(),
        Event::AuthFailed {
            message: "Wrong password. Try again.".into()
        }
    );
    // A typed name that is not listed gets the generic message.
    f.call("createSession", "ghost");
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "s3cret");
    assert_eq!(
        f.signal(),
        Event::AuthFailed {
            message: "Wrong username or password. Try again.".into()
        }
    );
    // respond without a session is an error, not a crash.
    f.call("respond", "s3cret");
    assert!(matches!(f.signal(), Event::ErrorOccurred { .. }));
    f.call("createSession", "amara");
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "s3cret");
    assert_eq!(f.signal(), Event::AuthSucceeded);
}

#[test]
fn backend_multi_prompt_and_switching_user() {
    let f = fixture(config());
    f.call("createSession", "amara");
    assert_eq!(f.signal(), prompt_event());
    // Picking another user cancels the open session first.
    f.call("createSession", "otp");
    assert_eq!(
        f.signal(),
        Event::InfoMessage {
            text: "Your password expires in 3 days.".into()
        }
    );
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "pw");
    assert_eq!(
        f.signal(),
        Event::PromptRequested {
            secret: false,
            text: "One-time code:".into()
        }
    );
    f.call("respond", "123456");
    assert_eq!(f.signal(), Event::AuthSucceeded);
    f.call("cancelSession", "");
    f.call("startSession", "lugh-session");
    assert!(matches!(f.signal(), Event::ErrorOccurred { .. }));
}

#[test]
fn backend_start_failure_reports_and_recovers() {
    let mut cfg = config();
    cfg.fail_start = true;
    let f = fixture(cfg);
    f.call("createSession", "amara");
    assert_eq!(f.signal(), prompt_event());
    f.call("respond", "s3cret");
    assert_eq!(f.signal(), Event::AuthSucceeded);
    f.call("startSession", "lugh-session --flag");
    assert_eq!(
        f.signal(),
        Event::ErrorOccurred {
            message: "Couldn't start the session. Try again.".into()
        }
    );
    assert!(!f.paths.state_dir.join("state.json").exists());
    f.call("createSession", "amara");
    assert_eq!(f.signal(), prompt_event());
}

#[test]
fn backend_without_greetd_reports_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, events) = mpsc::channel();
    let backend = Backend::start(
        Options {
            socket: Some(dir.path().join("missing.sock")),
            ..Options::default()
        },
        move |event| {
            let _ = tx.send(event);
        },
    );
    assert!(backend.call("createSession", "amara".to_owned()));
    let error = std::iter::from_fn(|| events.recv_timeout(WAIT).ok())
        .find(|e| matches!(e, Event::ErrorOccurred { .. }));
    assert!(error.is_some());
}

#[test]
fn demo_mode_logs_in_with_the_demo_password() {
    let (tx, events) = mpsc::channel();
    let backend = Backend::start(
        Options {
            demo: true,
            ..Options::default()
        },
        move |event| {
            let _ = tx.send(event);
        },
    );
    assert_eq!(backend.initial().users.len(), 3);
    let signal = || next_signal(&events);
    assert!(backend.call("createSession", "keza".to_owned()));
    assert_eq!(signal(), prompt_event());
    assert!(backend.call("respond", "lugh".to_owned()));
    assert_eq!(signal(), Event::AuthSucceeded);
    assert!(backend.call("startSession", "lugh-session".to_owned()));
    assert_eq!(signal(), Event::SessionStarted);
}
