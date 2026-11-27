//! Shared core of the `wm`, `apps` and `launcher` services.
//!
//! The three services are views of one [`Hub`]: the window-manager state
//! ([`crate::wm::WmState`]), the app index and launch history (inside
//! [`Launcher`]) and what was last published to the UI. One mutex guards it
//! all; nothing slow happens under it (socket round trips and process
//! spawning run outside, on the runtime's blocking pool).
//!
//! Threads: one event thread for the whole core ([`events::run_loop`]). It blocks on
//! the compositor's event stream, so an idle desktop causes no wakeups. It
//! only uses timeouts while something is pending: a geometry refresh
//! (150 ms debounce) or a coalesced title update (≤ 10 patches/s).
//!
//! Publishing is by comparison: every `sync_*` rebuilds a small typed view,
//! compares it with what the UI already has and patches only the keys that
//! differ, so a patch never carries an unchanged array.

mod calls;
mod events;
pub(crate) mod model;
mod state;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};

use serde_json::Value;

use super::super::{Context, Sink};
use crate::config::DesktopConfig;
use crate::launch::{AppLauncher, ScopeManager, SystemdScopes};
use crate::launcher::Launcher;
use crate::wm::hyprland::HyprlandAdapter;
use crate::wm::{CompositorAdapter, WmEvent};
use state::State;

/// What the desktop services run on. [`DesktopParts::from_env`] is the
/// session's; tests pass a fake compositor, a temporary app index and
/// [`crate::launch::NoScopes`].
#[derive(Debug)]
pub struct DesktopParts {
    /// The compositor, or `None` when the session has none we can talk to
    /// (`wm.available` stays `false`, nothing retries).
    pub adapter: Option<Arc<dyn CompositorAdapter>>,
    /// App index, history, aliases and providers. The open-windows provider
    /// is added by the hub.
    pub launcher: Launcher,
    /// Where started apps get their systemd scope.
    pub scopes: Arc<dyn ScopeManager>,
}

impl DesktopParts {
    /// Hyprland when `HYPRLAND_INSTANCE_SIGNATURE` names a live instance,
    /// the installed apps, the user's history, scopes on the user's systemd.
    #[must_use]
    pub fn from_env() -> Self {
        let adapter = match HyprlandAdapter::from_env() {
            Ok(a) => Some(Arc::new(a) as Arc<dyn CompositorAdapter>),
            Err(e) => {
                tracing::info!(%e, "no Hyprland in this session; window management is off");
                None
            }
        };
        Self {
            adapter,
            launcher: Launcher::from_env(),
            scopes: Arc::new(SystemdScopes::new()),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// State and handles shared by the services, the event thread and the
/// background jobs.
#[derive(Debug)]
pub(crate) struct Inner {
    sink: Sink,
    ctx: Context,
    adapter: Option<Arc<dyn CompositorAdapter>>,
    apps: AppLauncher<Arc<dyn ScopeManager>>,
    st: Mutex<State>,
    stop: AtomicBool,
    /// Wakes the event thread out of its blocking wait (set while a stream
    /// is open).
    waker: Mutex<Option<Sender<WmEvent>>>,
}

/// The shared core. Dropping the last reference stops the event thread.
#[derive(Debug)]
pub(crate) struct Hub {
    pub(crate) inner: Arc<Inner>,
    stop_tx: Sender<()>,
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        let _ = self.stop_tx.send(());
        if let Some(tx) = lock(&self.inner.waker).as_ref() {
            let _ = tx.send(WmEvent::Unknown {
                name: "lugh-stop".into(),
                data: String::new(),
            });
        }
    }
}

type Registry = Mutex<Vec<(Weak<RwLock<DesktopConfig>>, Weak<Hub>)>>;

/// Hubs by the core they belong to (a core is identified by its shared
/// config), so `wm::start`, `apps::start` and `launcher::start` of one
/// `ShellCore` get the same hub without the caller threading it through.
static HUBS: Registry = Mutex::new(Vec::new());

impl Hub {
    /// The hub of `ctx`'s core, created from the environment on first use.
    pub(crate) fn for_context(ctx: &Context) -> Arc<Self> {
        let mut hubs = lock(&HUBS);
        hubs.retain(|(cfg, hub)| cfg.strong_count() > 0 && hub.strong_count() > 0);
        let found = hubs.iter().find_map(|(cfg, hub)| {
            let cfg = cfg.upgrade()?;
            Arc::ptr_eq(&cfg, &ctx.config)
                .then(|| hub.upgrade())
                .flatten()
        });
        if let Some(hub) = found {
            return hub;
        }
        let hub = Self::start(ctx, DesktopParts::from_env());
        hubs.push((Arc::downgrade(&ctx.config), Arc::downgrade(&hub)));
        hub
    }

    /// A hub over explicit parts.
    pub(crate) fn start(ctx: &Context, parts: DesktopParts) -> Arc<Self> {
        let DesktopParts {
            adapter,
            launcher,
            scopes,
        } = parts;
        let inner = Arc::new(Inner {
            sink: ctx.sink.clone(),
            ctx: ctx.clone(),
            adapter: adapter.clone(),
            apps: AppLauncher::with_scopes(scopes),
            st: Mutex::new(State::new(launcher)),
            stop: AtomicBool::new(false),
            waker: Mutex::new(None),
        });
        {
            // First views; nobody listens yet, so the patches are dropped.
            let quiet = Sink::new(|_| {});
            let pinned = inner.pinned();
            let mut st = inner.state();
            st.sync_installed(&quiet);
            st.sync_recent(&quiet);
            st.sync_dock(&quiet, &pinned);
        }
        let (stop_tx, stop_rx) = mpsc::channel();
        if let Some(adapter) = adapter {
            let weak = Arc::downgrade(&inner);
            let spawned = std::thread::Builder::new()
                .name("lugh-wm".into())
                .spawn(move || events::run_loop(&weak, adapter.as_ref(), &stop_rx));
            if let Err(e) = spawned {
                tracing::error!(%e, "cannot start the window-manager thread");
            }
        }
        Arc::new(Self { inner, stop_tx })
    }
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.st)
    }

    fn pinned(&self) -> Vec<String> {
        let config = self.ctx.config.read();
        config
            .unwrap_or_else(PoisonError::into_inner)
            .dock
            .pinned
            .clone()
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    // ---- snapshots of service state -------------------------------------

    pub(crate) fn wm_state(&self) -> Value {
        self.state().wm_state()
    }

    pub(crate) fn apps_state(&self) -> Value {
        self.state().apps_state()
    }

    pub(crate) fn launcher_state(&self) -> Value {
        self.state().launcher_state()
    }
}

/// Starts the three services over explicit parts (tests, custom front-ends).
/// The services share one hub; dropping all three stops its thread.
#[must_use]
pub fn start_desktop(ctx: &Context, parts: DesktopParts) -> Vec<Box<dyn super::super::Service>> {
    let hub = Hub::start(ctx, parts);
    vec![
        Box::new(super::WmService::new(Arc::clone(&hub))),
        Box::new(super::super::apps::AppsService::new(Arc::clone(&hub))),
        Box::new(super::super::launcher::LauncherService::new(hub)),
    ]
}
