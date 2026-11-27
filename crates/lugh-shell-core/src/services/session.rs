//! `Services.session`: who is logged in, the lock, and power actions.
//!
//! State: `userName`, `realName`, `avatar`, `hostName`, `osVersion`,
//! `locked`, `authenticating`, `authError`, `canSuspend`, `lastError`,
//! `idleInhibited`.
//! Methods: `lock()`, `unlock(password)`, `logout()`, `restart()`,
//! `shutdown()`, `suspend()`, `setIdleInhibit(on)`. Signal: `unlocked()`.
//!
//! "Keep awake" (`setIdleInhibit(true)`) holds a logind *block* inhibitor for
//! `idle`; `idleInhibited` is true exactly while it is held. When logind
//! refuses, `idleInhibited` stays false and `lastError` says why.
//!
//! The lock (ADR-029) is decided by the pure state machine in
//! [`lock`]; this module only carries out its effects:
//!
//! - the flag file `$XDG_RUNTIME_DIR/lugh/locked` (0600, directory 0700)
//!   exists exactly while the session is locked, so a restarted shell starts
//!   locked (`locked: true` is in the very first state);
//! - passwords are checked on a blocking thread through [`auth`] (PAM), are
//!   never logged and are overwritten as soon as the check returns;
//! - logind's `Lock`/`Unlock` signals for our session lock/unlock, and a
//!   *delay* sleep inhibitor makes sure the lock is on screen before the
//!   machine sleeps.
//!
//! Nothing here polls: timers exist only while a retry delay is running.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde_json::{Map, Value, json};

use super::{CallError, Context, Service, Sink, args};

mod auth;
mod flag;
mod identity;
mod idle;
mod lock;
mod logind;
mod power;
mod watch;

use auth::{Authenticator, Secret};
use flag::{FileFlag, FlagStore};
use identity::Identity;
use idle::{Idle, IdleInhibitor, LogindIdle};
use lock::{Effect, Input, LockMachine, LockView};
use logind::{Logind, PowerAction};

const NAME: &str = "session";

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let me = identity::read();
    let avatar = watch::local_avatar(&me);
    let inner = Inner::new(
        ctx.sink.clone(),
        ctx.runtime.clone(),
        auth::system(),
        Arc::new(LogindIdle),
        Box::new(FileFlag::from_env(me.uid)),
        me,
        avatar,
    );
    ctx.runtime.spawn(watch::watch_logind(Arc::clone(&inner)));
    ctx.runtime.spawn(watch::fetch_avatar(Arc::clone(&inner)));
    Box::new(SessionService(inner))
}

/// State that changes outside the lock machine.
#[derive(Debug, Default)]
struct Extra {
    avatar: String,
    can_suspend: bool,
    last_error: String,
}

struct Inner {
    sink: Sink,
    runtime: tokio::runtime::Handle,
    auth: Arc<dyn Authenticator>,
    idle_source: Arc<dyn IdleInhibitor>,
    flag: Box<dyn FlagStore>,
    me: Identity,
    machine: Mutex<LockMachine>,
    extra: Mutex<Extra>,
    idle: Mutex<Idle>,
    logind: tokio::sync::OnceCell<Logind>,
}

impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("session::Inner")
            .field("user", &self.me.user_name)
            .field("machine", &self.machine)
            .finish_non_exhaustive()
    }
}

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// The keys of `after` that differ from `before`.
fn lock_diff(before: &LockView, after: &LockView) -> Map<String, Value> {
    let mut d = Map::new();
    if before.locked != after.locked {
        d.insert("locked".into(), after.locked.into());
    }
    if before.authenticating != after.authenticating {
        d.insert("authenticating".into(), after.authenticating.into());
    }
    if before.auth_error != after.auth_error {
        d.insert("authError".into(), after.auth_error.clone().into());
    }
    d
}

impl Inner {
    fn new(
        sink: Sink,
        runtime: tokio::runtime::Handle,
        auth: Arc<dyn Authenticator>,
        idle_source: Arc<dyn IdleInhibitor>,
        flag: Box<dyn FlagStore>,
        me: Identity,
        avatar: String,
    ) -> Arc<Self> {
        let machine = LockMachine::new(flag.exists());
        Arc::new(Self {
            sink,
            runtime,
            auth,
            idle_source,
            flag,
            me,
            machine: Mutex::new(machine),
            extra: Mutex::new(Extra {
                avatar,
                ..Extra::default()
            }),
            idle: Mutex::new(Idle::default()),
            logind: tokio::sync::OnceCell::new(),
        })
    }

    fn state(&self) -> Value {
        let view = guard(&self.machine).view();
        let extra = guard(&self.extra);
        let idle_inhibited = guard(&self.idle).fd.is_some();
        json!({
            "userName": self.me.user_name,
            "realName": self.me.real_name,
            "avatar": extra.avatar,
            "hostName": self.me.host_name,
            "osVersion": self.me.os_version,
            "locked": view.locked,
            "authenticating": view.authenticating,
            "authError": view.auth_error,
            "canSuspend": extra.can_suspend,
            "lastError": extra.last_error,
            "idleInhibited": idle_inhibited,
        })
    }

    /// Feeds the machine and carries out everything but `StartAuth`, which
    /// the caller (who holds the password) does. The machine stays locked
    /// until the patch is sent, so patches leave in the order of the changes.
    fn apply(self: &Arc<Self>, input: Input) -> Vec<Effect> {
        let mut machine = guard(&self.machine);
        let before = machine.view();
        let effects = machine.handle(input);
        let after = machine.view();
        for effect in &effects {
            match *effect {
                Effect::WriteFlag => {
                    if let Err(e) = self.flag.set() {
                        tracing::error!(%e, "could not write the locked flag; a shell restart would unlock");
                    }
                }
                Effect::RemoveFlag => {
                    if let Err(e) = self.flag.clear() {
                        tracing::error!(%e, "could not remove the locked flag");
                    }
                }
                Effect::ClearErrorAfter(delay) => {
                    let inner = Arc::clone(self);
                    self.runtime.spawn(async move {
                        tokio::time::sleep(delay).await;
                        inner.apply(Input::RetryElapsed {
                            now: Instant::now(),
                        });
                    });
                }
                Effect::StartAuth | Effect::EmitUnlocked => {}
            }
        }
        self.sink
            .patch(NAME, Value::Object(lock_diff(&before, &after)));
        if effects.contains(&Effect::EmitUnlocked) {
            tracing::info!("session unlocked");
            self.sink.signal(NAME, "unlocked", Vec::new());
        }
        if !before.locked && after.locked {
            tracing::info!("session locked");
        }
        effects
    }

    fn unlock(self: &Arc<Self>, password: Secret) {
        let effects = self.apply(Input::UnlockRequested {
            now: Instant::now(),
        });
        if !effects.contains(&Effect::StartAuth) {
            return; // `password` is wiped on drop
        }
        let inner = Arc::clone(self);
        self.runtime.spawn_blocking(move || {
            let outcome = inner.auth.authenticate(&inner.me.user_name, &password);
            drop(password);
            inner.apply(Input::AuthFinished {
                outcome,
                now: Instant::now(),
            });
        });
    }

    fn set_extra(&self, change: impl FnOnce(&mut Extra) -> Value) {
        let mut extra = guard(&self.extra);
        let patch = change(&mut extra);
        self.sink.patch(NAME, patch);
    }

    fn set_last_error(&self, message: String) {
        self.set_extra(|extra| {
            if extra.last_error == message {
                return json!({});
            }
            extra.last_error.clone_from(&message);
            json!({ "lastError": message })
        });
    }

    async fn logind(&self) -> zbus::Result<&Logind> {
        self.logind
            .get_or_try_init(|| {
                let id = std::env::var("XDG_SESSION_ID").ok();
                Logind::connect(id, self.me.uid)
            })
            .await
    }
}

/// The `session` service.
#[derive(Debug)]
struct SessionService(Arc<Inner>);

impl Service for SessionService {
    fn name(&self) -> &'static str {
        NAME
    }

    fn state(&self) -> Value {
        self.0.state()
    }

    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        let inner = &self.0;
        match method {
            "lock" => {
                inner.apply(Input::Lock);
            }
            "unlock" => {
                // Read by hand (not `args::string`): the one copy of the
                // password this crate owns is the `Secret`.
                let password = a
                    .first()
                    .and_then(Value::as_str)
                    .map(Secret::new)
                    .ok_or_else(|| CallError::BadArgs("argument 0: expected a string".into()))?;
                inner.unlock(password);
            }
            "logout" => inner.logout(),
            "restart" => inner.power(PowerAction::Reboot),
            "shutdown" => inner.power(PowerAction::PowerOff),
            "suspend" => inner.power(PowerAction::Suspend),
            "setIdleInhibit" => inner.set_idle_inhibit(args::bool(a, 0)?),
            other => return Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        }
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests;
