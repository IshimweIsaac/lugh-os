//! The lock machine, input by input and exhaustively.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Requests an unlock and finishes it with `outcome`, both at `now`.
fn attempt(m: &mut LockMachine, outcome: AuthOutcome, now: Instant) -> Vec<Effect> {
    assert_eq!(
        m.handle(Input::UnlockRequested { now }),
        [Effect::StartAuth],
        "attempt must be allowed"
    );
    assert!(m.view().authenticating);
    m.handle(Input::AuthFinished { outcome, now })
}

#[test]
fn starts_from_the_flag() {
    assert!(!LockMachine::new(false).view().locked);
    let m = LockMachine::new(true);
    assert_eq!(
        m.view(),
        LockView {
            locked: true,
            authenticating: false,
            auth_error: String::new()
        }
    );
}

#[test]
fn lock_writes_the_flag_every_time() {
    let mut m = LockMachine::new(false);
    assert_eq!(m.handle(Input::Lock), [Effect::WriteFlag]);
    assert!(m.view().locked);
    assert_eq!(m.handle(Input::Lock), [Effect::WriteFlag]);
    assert!(m.view().locked);
}

#[test]
fn granted_unlocks_once() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    assert_eq!(
        attempt(&mut m, AuthOutcome::Granted, t),
        [Effect::RemoveFlag, Effect::EmitUnlocked]
    );
    assert_eq!(
        m.view(),
        LockView {
            locked: false,
            authenticating: false,
            auth_error: String::new()
        }
    );
    // Unlocking an unlocked session does nothing at all.
    assert!(m.handle(Input::UnlockRequested { now: t }).is_empty());
    assert!(!m.view().authenticating);
}

#[test]
fn denied_keeps_locked_and_explains() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    assert!(attempt(&mut m, AuthOutcome::Denied, t).is_empty());
    let v = m.view();
    assert!(v.locked && !v.authenticating);
    assert_eq!(v.auth_error, MSG_WRONG);
    // The next request clears the message while it runs.
    assert_eq!(
        m.handle(Input::UnlockRequested { now: t }),
        [Effect::StartAuth]
    );
    assert_eq!(m.view().auth_error, "");
}

#[test]
fn unavailable_is_not_counted() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    for _ in 0..10 {
        assert!(attempt(&mut m, AuthOutcome::Unavailable, t).is_empty());
        assert_eq!(m.view().auth_error, MSG_UNAVAILABLE);
        assert!(m.view().locked);
    }
}

#[test]
fn a_result_without_a_request_never_unlocks() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    let granted = Input::AuthFinished {
        outcome: AuthOutcome::Granted,
        now: t,
    };
    assert!(m.handle(granted).is_empty());
    assert!(m.view().locked);
    // Nor a second result for one request.
    assert!(attempt(&mut m, AuthOutcome::Denied, t).is_empty());
    assert!(m.handle(granted).is_empty());
    assert!(m.view().locked);
}

#[test]
fn one_authentication_at_a_time() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    assert_eq!(
        m.handle(Input::UnlockRequested { now: t }),
        [Effect::StartAuth]
    );
    assert!(m.handle(Input::UnlockRequested { now: t }).is_empty());
    assert!(m.view().authenticating);
}

#[test]
fn delays_grow_and_cap() {
    assert_eq!(delay_after(0), None);
    assert_eq!(delay_after(2), None);
    let got: Vec<u64> = (3..=9)
        .filter_map(delay_after)
        .map(|d| d.as_secs())
        .collect();
    assert_eq!(got, [2, 4, 8, 16, 30, 30, 30]);
    assert_eq!(delay_after(u32::MAX), Some(MAX_DELAY));
}

#[test]
fn third_failure_starts_the_backoff() {
    let mut now = Instant::now();
    let mut m = LockMachine::new(true);
    assert!(attempt(&mut m, AuthOutcome::Denied, now).is_empty());
    assert!(attempt(&mut m, AuthOutcome::Denied, now).is_empty());
    assert_eq!(
        attempt(&mut m, AuthOutcome::Denied, now),
        [Effect::ClearErrorAfter(secs(2))]
    );
    assert_eq!(m.view().auth_error, "Too many attempts. Try again in 2 s.");

    // Too early: refused without authenticating, with the time left.
    now += Duration::from_millis(500);
    assert!(m.handle(Input::UnlockRequested { now }).is_empty());
    assert!(!m.view().authenticating);
    assert_eq!(m.view().auth_error, "Too many attempts. Try again in 2 s.");
    now += Duration::from_millis(1000);
    assert!(m.handle(Input::UnlockRequested { now }).is_empty());
    assert_eq!(m.view().auth_error, "Too many attempts. Try again in 1 s.");

    // An early timer changes nothing; the real one clears the message.
    assert!(m.handle(Input::RetryElapsed { now }).is_empty());
    assert_ne!(m.view().auth_error, "");
    now += Duration::from_millis(500);
    assert!(m.handle(Input::RetryElapsed { now }).is_empty());
    assert_eq!(m.view().auth_error, "");

    // Fourth failure: 4 s; then 8 s.
    assert_eq!(
        attempt(&mut m, AuthOutcome::Denied, now),
        [Effect::ClearErrorAfter(secs(4))]
    );
    assert_eq!(m.view().auth_error, "Too many attempts. Try again in 4 s.");
    now += secs(4);
    assert_eq!(
        attempt(&mut m, AuthOutcome::Denied, now),
        [Effect::ClearErrorAfter(secs(8))]
    );
    assert_eq!(m.view().auth_error, "Too many attempts. Try again in 8 s.");
}

#[test]
fn relocking_does_not_reset_the_backoff_but_success_does() {
    let mut now = Instant::now();
    let mut m = LockMachine::new(true);
    for _ in 0..3 {
        let _ = attempt(&mut m, AuthOutcome::Denied, now);
        now += secs(60);
    }
    now -= secs(60);
    assert_eq!(m.handle(Input::Lock), [Effect::WriteFlag]);
    assert!(m.handle(Input::UnlockRequested { now }).is_empty());
    assert!(m.view().auth_error.starts_with("Too many attempts"));

    now += secs(2);
    assert_eq!(
        attempt(&mut m, AuthOutcome::Granted, now),
        [Effect::RemoveFlag, Effect::EmitUnlocked]
    );
    // Locked again later: three free attempts again.
    let _ = m.handle(Input::Lock);
    assert!(attempt(&mut m, AuthOutcome::Denied, now).is_empty());
    assert_eq!(m.view().auth_error, MSG_WRONG);
}

#[test]
fn external_unlock() {
    let t = Instant::now();
    let mut m = LockMachine::new(false);
    assert!(m.handle(Input::ExternalUnlock).is_empty());

    let _ = m.handle(Input::Lock);
    let _ = attempt(&mut m, AuthOutcome::Denied, t);
    assert_eq!(
        m.handle(Input::ExternalUnlock),
        [Effect::RemoveFlag, Effect::EmitUnlocked]
    );
    assert_eq!(
        m.view(),
        LockView {
            locked: false,
            authenticating: false,
            auth_error: String::new()
        }
    );
}

#[test]
fn external_unlock_during_authentication_emits_once() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    assert_eq!(
        m.handle(Input::UnlockRequested { now: t }),
        [Effect::StartAuth]
    );
    assert_eq!(
        m.handle(Input::ExternalUnlock),
        [Effect::RemoveFlag, Effect::EmitUnlocked]
    );
    // The late result only ends `authenticating`, whatever it says.
    let late = Input::AuthFinished {
        outcome: AuthOutcome::Denied,
        now: t,
    };
    assert!(m.handle(late).is_empty());
    assert_eq!(
        m.view(),
        LockView {
            locked: false,
            authenticating: false,
            auth_error: String::new()
        }
    );
}

#[test]
fn lock_during_authentication_stays_locked_on_denial() {
    let t = Instant::now();
    let mut m = LockMachine::new(true);
    assert_eq!(
        m.handle(Input::UnlockRequested { now: t }),
        [Effect::StartAuth]
    );
    assert_eq!(m.handle(Input::Lock), [Effect::WriteFlag]);
    let denied = Input::AuthFinished {
        outcome: AuthOutcome::Denied,
        now: t,
    };
    assert!(m.handle(denied).is_empty());
    assert!(m.view().locked);
}

/// Every input in every reachable state: `locked` only ever becomes false
/// through a granted authentication that was started, or ExternalUnlock.
#[test]
fn exhaustive_unlock_paths() {
    let t = Instant::now();
    let inputs = [
        Input::Lock,
        Input::UnlockRequested { now: t },
        Input::AuthFinished {
            outcome: AuthOutcome::Granted,
            now: t,
        },
        Input::AuthFinished {
            outcome: AuthOutcome::Denied,
            now: t,
        },
        Input::AuthFinished {
            outcome: AuthOutcome::Unavailable,
            now: t,
        },
        Input::ExternalUnlock,
        Input::RetryElapsed { now: t + secs(60) },
    ];
    // All input sequences of length 5 from the locked state.
    let n = inputs.len();
    for code in 0..n.pow(5) {
        let mut m = LockMachine::new(true);
        let mut c = code;
        for _ in 0..5 {
            let input = inputs[c % n];
            c /= n;
            let before = m.view();
            let effects = m.handle(input);
            let after = m.view();
            if before.locked && !after.locked {
                let legit = match input {
                    Input::AuthFinished {
                        outcome: AuthOutcome::Granted,
                        ..
                    } => before.authenticating,
                    Input::ExternalUnlock => true,
                    _ => false,
                };
                assert!(legit, "unlocked by {input:?} from {before:?}");
                assert_eq!(effects, [Effect::RemoveFlag, Effect::EmitUnlocked]);
            } else {
                assert!(!effects.contains(&Effect::EmitUnlocked));
                assert!(!effects.contains(&Effect::RemoveFlag));
            }
            if !before.locked && after.locked {
                assert_eq!(input, Input::Lock);
            }
            if effects.contains(&Effect::StartAuth) {
                assert!(before.locked && !before.authenticating && after.authenticating);
            }
            if !after.locked {
                assert_eq!(after.auth_error, "");
            }
        }
    }
}
