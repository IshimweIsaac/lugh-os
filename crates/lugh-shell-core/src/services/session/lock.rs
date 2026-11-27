//! The lock state machine (ADR-029). Pure: no I/O, no clock of its own.
//!
//! The service feeds it [`Input`]s and carries out the [`Effect`]s it
//! returns. Everything security-relevant is decided here so it can be tested
//! exhaustively:
//!
//! - the session unlocks only on a granted authentication that this machine
//!   started, or on logind's `Unlock` (root/polkit-gated);
//! - one authentication at a time;
//! - from the third consecutive failure on, a growing delay before the next
//!   attempt (2 s, 4 s, 8 s, 16 s, then 30 s). Locking again does not reset it.

use std::time::{Duration, Instant};

/// Consecutive failures allowed before delays start.
pub(crate) const FREE_ATTEMPTS: u32 = 3;
/// Longest delay between attempts.
pub(crate) const MAX_DELAY: Duration = Duration::from_secs(30);

/// Message for a wrong password.
pub(crate) const MSG_WRONG: &str = "Wrong password. Try again.";
/// Message when the password could not be checked at all.
pub(crate) const MSG_UNAVAILABLE: &str = "Could not check the password. Try again.";

/// How an authentication attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthOutcome {
    /// The password is right and the account may be used.
    Granted,
    /// Wrong password (or the account is not allowed in).
    Denied,
    /// The check itself failed (no PAM, helper missing, …).
    Unavailable,
}

/// Something that happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Input {
    /// `session.lock()`, logind `Lock`, or the system is about to sleep.
    Lock,
    /// `session.unlock(password)` was called.
    UnlockRequested {
        /// Now.
        now: Instant,
    },
    /// The authentication started by [`Effect::StartAuth`] finished.
    AuthFinished {
        /// Its result.
        outcome: AuthOutcome,
        /// Now.
        now: Instant,
    },
    /// logind `Unlock` for our session (`loginctl unlock-session`).
    ExternalUnlock,
    /// The timer set by [`Effect::ClearErrorAfter`] fired.
    RetryElapsed {
        /// Now.
        now: Instant,
    },
}

/// What the service must do after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Create the `locked` flag file.
    WriteFlag,
    /// Remove the `locked` flag file.
    RemoveFlag,
    /// Check the password given with the unlock request.
    StartAuth,
    /// Emit `session.unlocked()`.
    EmitUnlocked,
    /// Send [`Input::RetryElapsed`] after this long.
    ClearErrorAfter(Duration),
}

/// The QML-visible part of the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LockView {
    pub(crate) locked: bool,
    pub(crate) authenticating: bool,
    pub(crate) auth_error: String,
}

/// See the module docs.
#[derive(Debug)]
pub(crate) struct LockMachine {
    locked: bool,
    authenticating: bool,
    auth_error: String,
    failures: u32,
    retry_at: Option<Instant>,
}

/// Delay imposed after `failures` consecutive failures.
pub(crate) fn delay_after(failures: u32) -> Option<Duration> {
    if failures < FREE_ATTEMPTS {
        return None;
    }
    let exp = (failures - FREE_ATTEMPTS + 1).min(5);
    Some(Duration::from_secs(1 << exp).min(MAX_DELAY))
}

fn too_many(remaining: Duration) -> String {
    // Round up: "0 s" would invite an attempt that is refused.
    let secs = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
    format!("Too many attempts. Try again in {} s.", secs.max(1))
}

impl LockMachine {
    /// `flag_exists`: the `locked` flag survived from a previous shell
    /// process, so this one starts locked.
    pub(crate) fn new(flag_exists: bool) -> Self {
        Self {
            locked: flag_exists,
            authenticating: false,
            auth_error: String::new(),
            failures: 0,
            retry_at: None,
        }
    }

    pub(crate) fn view(&self) -> LockView {
        LockView {
            locked: self.locked,
            authenticating: self.authenticating,
            auth_error: self.auth_error.clone(),
        }
    }

    pub(crate) fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Lock => {
                if !self.locked {
                    self.locked = true;
                    self.auth_error.clear();
                }
                // Also when already locked: restores a flag that went missing.
                vec![Effect::WriteFlag]
            }
            Input::UnlockRequested { now } => {
                if !self.locked || self.authenticating {
                    return Vec::new();
                }
                if let Some(at) = self.retry_at
                    && at > now
                {
                    self.auth_error = too_many(at - now);
                    return Vec::new();
                }
                self.authenticating = true;
                self.auth_error.clear();
                vec![Effect::StartAuth]
            }
            Input::AuthFinished { outcome, now } => {
                if !self.authenticating {
                    // A result nobody asked for never changes anything.
                    return Vec::new();
                }
                self.authenticating = false;
                if !self.locked {
                    // Unlocked from outside meanwhile; nothing left to do.
                    return Vec::new();
                }
                match outcome {
                    AuthOutcome::Granted => self.open(),
                    AuthOutcome::Denied => {
                        self.failures = self.failures.saturating_add(1);
                        if let Some(delay) = delay_after(self.failures) {
                            self.retry_at = Some(now + delay);
                            self.auth_error = too_many(delay);
                            vec![Effect::ClearErrorAfter(delay)]
                        } else {
                            self.auth_error = MSG_WRONG.into();
                            Vec::new()
                        }
                    }
                    AuthOutcome::Unavailable => {
                        self.auth_error = MSG_UNAVAILABLE.into();
                        Vec::new()
                    }
                }
            }
            Input::ExternalUnlock => {
                if self.locked {
                    self.open()
                } else {
                    Vec::new()
                }
            }
            Input::RetryElapsed { now } => {
                if self.retry_at.is_some_and(|at| at <= now) && !self.authenticating {
                    self.retry_at = None;
                    if self.locked {
                        self.auth_error.clear();
                    }
                }
                Vec::new()
            }
        }
    }

    fn open(&mut self) -> Vec<Effect> {
        self.locked = false;
        self.auth_error.clear();
        self.failures = 0;
        self.retry_at = None;
        vec![Effect::RemoveFlag, Effect::EmitUnlocked]
    }
}

#[cfg(test)]
mod tests;
