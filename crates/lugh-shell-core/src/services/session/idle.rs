//! "Keep awake": a logind *block* inhibitor for `idle`.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde_json::json;
use zbus::zvariant::OwnedFd;

use super::power::reason;
use super::{Inner, NAME, guard};

pub(super) type InhibitFuture<'a> =
    Pin<Box<dyn Future<Output = zbus::Result<OwnedFd>> + Send + 'a>>;

/// Where the idle inhibitor comes from (logind; a fake in tests).
pub(super) trait IdleInhibitor: Send + Sync + fmt::Debug {
    /// Takes the inhibitor; it is released when the descriptor is dropped.
    fn inhibit<'a>(&'a self, inner: &'a Inner) -> InhibitFuture<'a>;
}

/// `org.freedesktop.login1.Manager.Inhibit("idle", …, "block")`.
#[derive(Debug)]
pub(super) struct LogindIdle;

impl IdleInhibitor for LogindIdle {
    fn inhibit<'a>(&'a self, inner: &'a Inner) -> InhibitFuture<'a> {
        Box::pin(async move { inner.logind().await?.inhibit_idle().await })
    }
}

/// The held inhibitor. `generation` counts `setIdleInhibit` calls, so an
/// answer that arrives after a newer call is dropped instead of stored.
#[derive(Debug, Default)]
pub(super) struct Idle {
    generation: u64,
    pub(super) fd: Option<OwnedFd>,
}

impl Inner {
    /// "Keep awake": takes or drops the idle inhibitor. Always patches
    /// `idleInhibited` with the outcome (the UI flips it optimistically).
    pub(super) fn set_idle_inhibit(self: &Arc<Self>, on: bool) {
        let mut idle = guard(&self.idle);
        idle.generation += 1;
        if !on || idle.fd.is_some() {
            if !on && idle.fd.take().is_some() {
                tracing::info!("keep awake off: idle inhibitor released");
            }
            self.sink.patch(NAME, json!({ "idleInhibited": on }));
            return;
        }
        let generation = idle.generation;
        drop(idle);
        let inner = Arc::clone(self);
        self.runtime.spawn(async move {
            inner.set_last_error(String::new());
            let taken = inner.idle_source.inhibit(&inner).await;
            let mut idle = guard(&inner.idle);
            if idle.generation != generation {
                return; // a newer call decided; a late descriptor is dropped here
            }
            match taken {
                Ok(fd) => {
                    idle.fd = Some(fd);
                    tracing::info!("keep awake on: idle inhibitor held");
                    inner.sink.patch(NAME, json!({ "idleInhibited": true }));
                }
                Err(e) => {
                    inner.sink.patch(NAME, json!({ "idleInhibited": false }));
                    drop(idle);
                    tracing::warn!(%e, "no idle inhibitor");
                    inner.set_last_error(format!(
                        "Could not keep the computer awake: {}",
                        reason(&e)
                    ));
                }
            }
        });
    }
}
