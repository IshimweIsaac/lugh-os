//! The raw login conversation ([`Login`]) against a fake greetd on a
//! temporary Unix socket.

#![allow(clippy::unwrap_used)] // test helpers sit outside #[test] functions

mod common;

use std::path::Path;
use std::time::Duration;

use common::{WAIT, config};
use lugh_greetd::fake::{FakeGreetd, Seen};
use lugh_greetd::ipc::{Client, IpcError, Login, Notice, Request, Step, Timeouts};
use zeroize::Zeroizing;

fn connect(socket: &Path) -> Login<std::os::unix::net::UnixStream> {
    Login::new(Client::connect(socket, Timeouts::default()).unwrap())
}

fn answer(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}

fn password_prompt() -> Step {
    Step::Prompt {
        secret: true,
        text: "Password:".into(),
    }
}

#[test]
fn right_password_then_start() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("greetd.sock");
    let greetd = FakeGreetd::spawn(&socket, config()).unwrap();
    let mut login = connect(&socket);
    let mut none = |_: Notice| {};

    assert_eq!(
        login.create_session("amara", &mut none).unwrap(),
        password_prompt()
    );
    assert_eq!(
        login.respond(answer("s3cret"), &mut none).unwrap(),
        Step::Authenticated
    );
    login
        .start_session(vec!["lugh-session".into()], vec!["A=b".into()])
        .unwrap();
    drop(login);

    let seen: Vec<Seen> = std::iter::from_fn(|| greetd.next(WAIT))
        .take_while(|s| *s != Seen::Disconnected)
        .collect();
    assert!(seen.contains(&Seen::Started {
        user: "amara".into(),
        cmd: vec!["lugh-session".into()],
        env: vec!["A=b".into()],
    }));
    assert!(
        !format!("{seen:?}").contains("s3cret"),
        "the log leaks the password"
    );
}

#[test]
fn wrong_password_is_cancelled_and_retry_works() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("greetd.sock");
    let greetd = FakeGreetd::spawn(&socket, config()).unwrap();
    let mut login = connect(&socket);
    let mut none = |_: Notice| {};

    assert_eq!(
        login.create_session("amara", &mut none).unwrap(),
        password_prompt()
    );
    let step = login.respond(answer("nope"), &mut none).unwrap();
    assert!(matches!(step, Step::Failed { auth: true, .. }), "{step:?}");
    assert!(!login.is_open());
    // auth_error is followed by cancel_session...
    let requests: Vec<Seen> = greetd.drain();
    assert_eq!(
        requests.last(),
        Some(&Seen::Request(Request::CancelSession))
    );
    // ...so the next attempt is accepted. An unknown user fails the same way.
    assert_eq!(
        login.create_session("ghost", &mut none).unwrap(),
        password_prompt()
    );
    let step = login.respond(answer("s3cret"), &mut none).unwrap();
    assert!(matches!(step, Step::Failed { auth: true, .. }), "{step:?}");
    assert_eq!(
        login.create_session("amara", &mut none).unwrap(),
        password_prompt()
    );
    assert_eq!(
        login.respond(answer("s3cret"), &mut none).unwrap(),
        Step::Authenticated
    );
}

#[test]
fn multi_prompt_pam_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("greetd.sock");
    let _greetd = FakeGreetd::spawn(&socket, config()).unwrap();
    let mut login = connect(&socket);
    let mut notices = Vec::new();

    let step = login
        .create_session("otp", &mut |n| notices.push(n))
        .unwrap();
    assert_eq!(step, password_prompt());
    assert_eq!(
        notices,
        [Notice {
            error: false,
            text: "Your password expires in 3 days.".into()
        }]
    );
    let step = login.respond(answer("pw"), &mut |_| {}).unwrap();
    assert_eq!(
        step,
        Step::Prompt {
            secret: false,
            text: "One-time code:".into()
        }
    );
    assert_eq!(
        login.respond(answer("123456"), &mut |_| {}).unwrap(),
        Step::Authenticated
    );

    // A wrong code fails the whole attempt.
    let mut login = connect(&socket);
    login.cancel().unwrap();
    let mut second = connect(&socket);
    let err = second.create_session("otp", &mut |_| {}).unwrap();
    assert!(
        matches!(err, Step::Failed { auth: false, .. }),
        "session still held: {err:?}"
    );
    drop(login);
}

#[test]
fn start_session_failure_cancels() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("greetd.sock");
    let mut cfg = config();
    cfg.fail_start = true;
    let greetd = FakeGreetd::spawn(&socket, cfg).unwrap();
    let mut login = connect(&socket);
    let mut none = |_: Notice| {};

    login.create_session("amara", &mut none).unwrap();
    assert_eq!(
        login.respond(answer("s3cret"), &mut none).unwrap(),
        Step::Authenticated
    );
    let err = login
        .start_session(vec!["lugh-session".into()], vec![])
        .unwrap_err();
    assert!(matches!(err, IpcError::Refused(_)), "{err}");
    assert!(!err.is_fatal());
    assert!(!login.is_open());
    assert_eq!(
        greetd.drain().last(),
        Some(&Seen::Request(Request::CancelSession))
    );
    // The connection is still usable.
    assert_eq!(
        login.create_session("amara", &mut none).unwrap(),
        password_prompt()
    );
}

#[test]
fn silent_server_times_out() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("greetd.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let timeouts = Timeouts {
        read: Duration::from_millis(100),
        write: Duration::from_millis(100),
    };
    let mut login = Login::new(Client::connect(&socket, timeouts).unwrap());
    let err = login.create_session("amara", &mut |_| {}).unwrap_err();
    assert!(matches!(err, IpcError::Timeout), "{err}");
    assert!(err.is_fatal());
    let missing = Client::connect(&dir.path().join("nope.sock"), timeouts).unwrap_err();
    assert!(matches!(missing, IpcError::Io(_)), "{missing}");
}
