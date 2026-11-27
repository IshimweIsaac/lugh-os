//! Scope unit names and the systemd calls that create scopes.

use std::fmt::{self, Write as _};
use std::hash::{BuildHasher, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::ScopeError;

/// Unit-name prefix of app scopes (systemd XDG convention: `app-<launcher>-`).
pub const SCOPE_PREFIX: &str = "app-lugh-";

/// systemd's limit on unit-name length.
pub const UNIT_NAME_MAX: usize = 255;

/// Escapes a string for use inside a unit name, like `systemd-escape`:
/// ASCII letters, digits, `:`, `_` and `.` (except a leading `.`) stay; `/`
/// becomes `-`; every other byte, including `-`, becomes `\xNN`.
///
/// At most `max` bytes are produced; an escape sequence is never cut.
pub fn escape_unit_component(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max));
    for (i, b) in s.bytes().enumerate() {
        let keep = b.is_ascii_alphanumeric() || b == b':' || b == b'_' || (b == b'.' && i > 0);
        let len = if keep || b == b'/' { 1 } else { 4 };
        if out.len() + len > max {
            break;
        }
        if keep {
            out.push(char::from(b));
        } else if b == b'/' {
            out.push('-');
        } else {
            let _ = write!(out, "\\x{b:02x}");
        }
    }
    out
}

/// A fresh scope name for an app: `app-lugh-<escaped app id>-<16 hex>.scope`,
/// at most [`UNIT_NAME_MAX`] bytes (long app ids are truncated).
pub fn scope_unit_name(app_id: &str) -> String {
    scope_unit_name_with(app_id, &random_hex())
}

pub(super) fn scope_unit_name_with(app_id: &str, random: &str) -> String {
    const SUFFIX: &str = ".scope";
    let app_id = app_id.trim();
    let app_id = if app_id.is_empty() { "unknown" } else { app_id };
    let budget = UNIT_NAME_MAX - SCOPE_PREFIX.len() - 1 - random.len() - SUFFIX.len();
    format!(
        "{SCOPE_PREFIX}{}-{random}{SUFFIX}",
        escape_unit_component(app_id, budget)
    )
}

/// 64 random bits as hex, from std's per-process random hash keys mixed with
/// a counter, the pid and the time (no extra dependency needed for this).
fn random_hex() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    h.write_u32(std::process::id());
    if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(t.as_nanos());
    }
    format!("{:016x}", h.finish())
}

/// Moves a running process into a new transient scope. Kept behind a trait
/// so launching is testable without a bus.
pub trait ScopeManager: Send + Sync + fmt::Debug {
    /// Creates `unit` containing `pid`.
    fn start_scope(&self, unit: &str, pid: u32, description: &str) -> Result<(), ScopeError>;
}

/// [`ScopeManager`] calling `StartTransientUnit` on the user's systemd over
/// the session bus. The connection is opened on first use and reopened after
/// a failure.
#[derive(Debug, Default)]
pub struct SystemdScopes {
    conn: Mutex<Option<zbus::blocking::Connection>>,
}

impl SystemdScopes {
    /// A manager that connects lazily.
    pub fn new() -> Self {
        Self::default()
    }

    fn connection(&self) -> Result<zbus::blocking::Connection, zbus::Error> {
        let mut guard = self
            .conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(conn) = guard.as_ref() {
            return Ok(conn.clone());
        }
        let conn = zbus::blocking::connection::Builder::session()?
            .method_timeout(Duration::from_secs(5))
            .build()?;
        *guard = Some(conn.clone());
        Ok(conn)
    }

    fn forget_connection(&self) {
        *self
            .conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

impl ScopeManager for SystemdScopes {
    fn start_scope(&self, unit: &str, pid: u32, description: &str) -> Result<(), ScopeError> {
        use zbus::zvariant::Value;

        let conn = self.connection()?;
        let properties: Vec<(&str, Value<'_>)> = vec![
            ("PIDs", Value::from(vec![pid])),
            ("CollectMode", Value::from("inactive-or-failed")),
            ("Description", Value::from(description)),
            ("Slice", Value::from("app.slice")),
        ];
        let aux: Vec<(&str, Vec<(&str, Value<'_>)>)> = Vec::new();
        let result = conn.call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "StartTransientUnit",
            &(unit, "fail", properties, aux),
        );
        match result {
            Ok(_) => Ok(()),
            Err(e) => {
                // A D-Bus error reply means the bus is fine; anything else
                // may be a dead connection, so open a new one next time.
                if !matches!(e, zbus::Error::MethodError(..)) {
                    self.forget_connection();
                }
                Err(e.into())
            }
        }
    }
}

impl<T: ScopeManager + ?Sized> ScopeManager for std::sync::Arc<T> {
    fn start_scope(&self, unit: &str, pid: u32, description: &str) -> Result<(), ScopeError> {
        (**self).start_scope(unit, pid, description)
    }
}

/// [`ScopeManager`] that does nothing (sessions without systemd, tests).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoScopes;

impl ScopeManager for NoScopes {
    fn start_scope(&self, _unit: &str, _pid: u32, _description: &str) -> Result<(), ScopeError> {
        Ok(())
    }
}
