//! The service against a fake authenticator, a fake idle inhibitor and a
//! temporary flag directory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use zbus::zvariant::OwnedFd;

use super::idle::{IdleInhibitor, InhibitFuture};
use super::lock::AuthOutcome;
use super::power::{power_failure, reason};
use super::*;
use crate::services::Event;

/// Grants exactly `"open sesame"`; remembers nothing else.
#[derive(Debug, Default)]
struct FakeAuth {
    calls: AtomicUsize,
    broken: AtomicBool,
}

impl Authenticator for FakeAuth {
    fn authenticate(&self, user: &str, password: &Secret) -> AuthOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(user, "amara");
        if self.broken.load(Ordering::SeqCst) {
            AuthOutcome::Unavailable
        } else if password.expose() == "open sesame" {
            AuthOutcome::Granted
        } else {
            AuthOutcome::Denied
        }
    }
}

/// Hands out `/dev/null` as the inhibitor, or fails like a refusing
/// logind when `broken`.
#[derive(Debug, Default)]
struct FakeIdle {
    calls: AtomicUsize,
    broken: AtomicBool,
}

impl IdleInhibitor for FakeIdle {
    fn inhibit<'a>(&'a self, _inner: &'a Inner) -> InhibitFuture<'a> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let broken = self.broken.load(Ordering::SeqCst);
        Box::pin(async move {
            if broken {
                return Err(zbus::Error::Failure("Access denied".into()));
            }
            let file = std::fs::File::open("/dev/null").map_err(zbus::Error::from)?;
            Ok(OwnedFd::from(std::os::fd::OwnedFd::from(file)))
        })
    }
}

struct Rig {
    svc: SessionService,
    events: mpsc::Receiver<Event>,
    auth: Arc<FakeAuth>,
    idle: Arc<FakeIdle>,
    flag_path: PathBuf,
    _dir: tempfile::TempDir,
    _rt: tokio::runtime::Runtime,
}

fn rig(locked_at_start: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("tempdir: {e}"));
    let flag_path = dir.path().join("lugh").join("locked");
    let flag = FileFlag {
        path: Some(flag_path.clone()),
    };
    if locked_at_start {
        flag.set().unwrap_or_else(|e| panic!("flag: {e}"));
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap_or_else(|e| panic!("runtime: {e}"));
    let (tx, events) = mpsc::channel();
    let sink = Sink::new(move |e| {
        let _ = tx.send(e);
    });
    let auth = Arc::new(FakeAuth::default());
    let idle = Arc::new(FakeIdle::default());
    let me = Identity {
        uid: 1000,
        user_name: "amara".into(),
        real_name: "Amara Nkusi".into(),
        home: None,
        host_name: "lugh-laptop".into(),
        os_version: "Lugh 0.1".into(),
    };
    let inner = Inner::new(
        sink,
        rt.handle().clone(),
        Arc::clone(&auth) as Arc<dyn Authenticator>,
        Arc::clone(&idle) as Arc<dyn IdleInhibitor>,
        Box::new(flag),
        me,
        String::new(),
    );
    Rig {
        svc: SessionService(inner),
        events,
        auth,
        idle,
        flag_path,
        _dir: dir,
        _rt: rt,
    }
}

impl Rig {
    fn call(&self, method: &str, args: &[Value]) {
        assert_eq!(self.svc.call(method, args), Ok(Value::Null), "{method}");
    }

    fn next(&self) -> Event {
        self.events
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|e| panic!("no event: {e}"))
    }

    fn next_patch(&self) -> Value {
        match self.next() {
            Event::Patch { service, data } => {
                assert_eq!(service, "session");
                Value::Object(data)
            }
            other @ Event::Signal { .. } => panic!("expected a patch, got {other:?}"),
        }
    }

    fn quiet(&self) {
        assert!(self.events.recv_timeout(Duration::from_millis(50)).is_err());
    }
}

#[test]
fn state_has_the_contract_keys_and_types() {
    let r = rig(false);
    assert_eq!(
        r.svc.state(),
        json!({
            "userName": "amara",
            "realName": "Amara Nkusi",
            "avatar": "",
            "hostName": "lugh-laptop",
            "osVersion": "Lugh 0.1",
            "locked": false,
            "authenticating": false,
            "authError": "",
            "canSuspend": false,
            "lastError": "",
            "idleInhibited": false,
        })
    );
    assert_eq!(r.svc.name(), "session");
    assert!(matches!(
        r.svc.call("selfDestruct", &[]),
        Err(CallError::UnknownMethod(_))
    ));
    assert!(matches!(
        r.svc.call("unlock", &[]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        r.svc.call("unlock", &[json!(42)]),
        Err(CallError::BadArgs(_))
    ));
}

#[test]
fn lock_writes_a_private_flag_and_patches_once() {
    use std::os::unix::fs::PermissionsExt as _;
    let r = rig(false);
    r.call("lock", &[]);
    assert_eq!(r.next_patch(), json!({ "locked": true }));
    let mode = |p: &std::path::Path| {
        std::fs::metadata(p)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or_else(|e| panic!("stat {}: {e}", p.display()))
    };
    assert_eq!(mode(&r.flag_path), 0o600);
    assert_eq!(mode(r.flag_path.parent().unwrap_or(&r.flag_path)), 0o700);
    // Locking a locked session: no patch (nothing changed).
    r.call("lock", &[]);
    r.quiet();
    assert_eq!(r.svc.state()["locked"], true);
}

#[test]
fn a_leftover_flag_means_locked_in_the_first_state() {
    let r = rig(true);
    assert_eq!(r.svc.state()["locked"], true);
    r.quiet();
}

#[test]
fn wrong_then_right_password() {
    let r = rig(true);
    r.call("unlock", &[json!("nope")]);
    assert_eq!(r.next_patch(), json!({ "authenticating": true }));
    assert_eq!(
        r.next_patch(),
        json!({ "authenticating": false, "authError": "Wrong password. Try again." })
    );
    assert!(r.flag_path.exists());
    assert_eq!(r.svc.state()["locked"], true);

    r.call("unlock", &[json!("open sesame")]);
    assert_eq!(
        r.next_patch(),
        json!({ "authenticating": true, "authError": "" })
    );
    assert_eq!(
        r.next_patch(),
        json!({ "authenticating": false, "locked": false })
    );
    assert_eq!(
        r.next(),
        Event::Signal {
            service: "session",
            name: "unlocked",
            args: vec![]
        }
    );
    assert!(!r.flag_path.exists());
    assert_eq!(r.auth.calls.load(Ordering::SeqCst), 2);
    r.quiet();
}

#[test]
fn unlock_when_not_locked_never_authenticates() {
    let r = rig(false);
    r.call("unlock", &[json!("open sesame")]);
    r.quiet();
    assert_eq!(r.auth.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn third_failure_delays_without_calling_the_authenticator() {
    let r = rig(true);
    for _ in 0..2 {
        r.call("unlock", &[json!("nope")]);
        let _ = r.next_patch();
        assert_eq!(r.next_patch()["authError"], "Wrong password. Try again.");
    }
    r.call("unlock", &[json!("nope")]);
    let _ = r.next_patch();
    assert_eq!(
        r.next_patch()["authError"],
        "Too many attempts. Try again in 2 s."
    );
    // Even the right password has to wait, and is not checked.
    r.call("unlock", &[json!("open sesame")]);
    r.quiet();
    assert_eq!(r.auth.calls.load(Ordering::SeqCst), 3);
    assert_eq!(r.svc.state()["locked"], true);
    // The message clears by itself when the delay is over …
    assert_eq!(
        r.events.recv_timeout(Duration::from_secs(5)).ok(),
        Some(Event::Patch {
            service: "session",
            data: lock_diff(
                &LockView {
                    locked: true,
                    authenticating: false,
                    auth_error: "x".into()
                },
                &LockView {
                    locked: true,
                    authenticating: false,
                    auth_error: String::new()
                }
            ),
        })
    );
    // … and then the right password works.
    r.call("unlock", &[json!("open sesame")]);
    assert_eq!(r.next_patch(), json!({ "authenticating": true }));
    assert_eq!(
        r.next_patch(),
        json!({ "authenticating": false, "locked": false })
    );
}

#[test]
fn a_broken_authenticator_keeps_the_session_locked() {
    let r = rig(true);
    r.auth.broken.store(true, Ordering::SeqCst);
    r.call("unlock", &[json!("open sesame")]);
    let _ = r.next_patch();
    assert_eq!(
        r.next_patch(),
        json!({
            "authenticating": false,
            "authError": "Could not check the password. Try again."
        })
    );
    assert_eq!(r.svc.state()["locked"], true);
    assert!(r.flag_path.exists());
}

#[test]
fn external_unlock_and_lock_signals() {
    let r = rig(false);
    r.svc.0.apply(Input::Lock);
    assert_eq!(r.next_patch(), json!({ "locked": true }));
    r.svc.0.apply(Input::ExternalUnlock);
    assert_eq!(r.next_patch(), json!({ "locked": false }));
    assert!(matches!(
        r.next(),
        Event::Signal {
            name: "unlocked",
            ..
        }
    ));
    assert!(!r.flag_path.exists());
}

#[test]
fn last_error_is_patched_only_when_it_changes() {
    let r = rig(false);
    r.svc.0.set_last_error(String::new());
    r.quiet();
    r.svc.0.set_last_error("Could not restart: no".into());
    assert_eq!(
        r.next_patch(),
        json!({ "lastError": "Could not restart: no" })
    );
    assert_eq!(r.svc.state()["lastError"], "Could not restart: no");
}

#[test]
fn keep_awake_holds_and_releases_the_inhibitor() {
    let r = rig(false);
    r.call("setIdleInhibit", &[json!(true)]);
    assert_eq!(r.next_patch(), json!({ "idleInhibited": true }));
    assert_eq!(r.svc.state()["idleInhibited"], true);
    // Already held: no second inhibitor, the state is confirmed.
    r.call("setIdleInhibit", &[json!(true)]);
    assert_eq!(r.next_patch(), json!({ "idleInhibited": true }));
    assert_eq!(r.idle.calls.load(Ordering::SeqCst), 1);
    r.call("setIdleInhibit", &[json!(false)]);
    assert_eq!(r.next_patch(), json!({ "idleInhibited": false }));
    assert!(guard(&r.svc.0.idle).fd.is_none());
    assert_eq!(r.svc.state()["idleInhibited"], false);
    r.quiet();
    assert!(matches!(
        r.svc.call("setIdleInhibit", &[json!("yes")]),
        Err(CallError::BadArgs(_))
    ));
}

#[test]
fn keep_awake_survives_a_refusing_logind() {
    let r = rig(false);
    r.idle.broken.store(true, Ordering::SeqCst);
    r.call("setIdleInhibit", &[json!(true)]);
    assert_eq!(r.next_patch(), json!({ "idleInhibited": false }));
    assert_eq!(
        r.next_patch(),
        json!({ "lastError": "Could not keep the computer awake: Access denied" })
    );
    assert_eq!(r.svc.state()["idleInhibited"], false);
    // The next attempt clears the message and works.
    r.idle.broken.store(false, Ordering::SeqCst);
    r.call("setIdleInhibit", &[json!(true)]);
    assert_eq!(r.next_patch(), json!({ "lastError": "" }));
    assert_eq!(r.next_patch(), json!({ "idleInhibited": true }));
}

#[test]
fn flag_without_a_runtime_dir_is_harmless() {
    let flag = FileFlag { path: None };
    assert!(!flag.exists());
    assert!(flag.set().is_ok());
    assert!(flag.clear().is_ok());
}

#[test]
fn error_reasons_are_plain() {
    assert_eq!(
        reason(&zbus::Error::Failure("boom".into())),
        zbus::Error::Failure("boom".into()).to_string()
    );
    assert_eq!(power_failure(PowerAction::Reboot), "Could not restart");
}
