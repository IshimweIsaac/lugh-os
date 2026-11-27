//! The event thread: follows the compositor's event stream, reconnecting
//! with backoff, and turns events into patches.

use std::sync::Weak;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::json;

use super::{Inner, lock};
use crate::wm::{CompositorAdapter, EventStream, WmEvent, WmSnapshot};

/// Geometry is re-read this long after the last event that may have moved
/// or resized a window.
const GEOMETRY_DEBOUNCE: Duration = Duration::from_millis(150);
/// Minimum spacing of patches caused only by title changes.
const TITLE_INTERVAL: Duration = Duration::from_millis(100);
const BACKOFF_START: Duration = Duration::from_millis(100);
const BACKOFF_MAX: Duration = Duration::from_secs(5);
/// Wait used when nothing is pending; the stream wakes us long before.
const IDLE_WAIT: Duration = Duration::from_secs(3600);

/// Sleeps up to `d`; `true` when the hub was dropped meanwhile.
fn stop_within(stop_rx: &Receiver<()>, d: Duration) -> bool {
    !matches!(stop_rx.recv_timeout(d), Err(RecvTimeoutError::Timeout))
}

fn apply_snapshot(inner: &Inner, snapshot: WmSnapshot) {
    let pinned = inner.pinned();
    let mut st = inner.state();
    let changes = st.wm.reset(snapshot);
    st.note(&changes);
    st.available = true;
    st.sync_wm(&inner.sink, &pinned);
}

fn set_unavailable(inner: &Inner) {
    let mut st = inner.state();
    st.available = false;
    if st.v_available {
        st.v_available = false;
        inner.sink.patch("wm", json!({ "available": false }));
    }
}

/// Whether the event may have changed a window's geometry (events never
/// carry it, so it is re-read from a snapshot a moment later).
fn moves_windows(ev: &WmEvent) -> bool {
    matches!(
        ev,
        WmEvent::OpenWindow { .. }
            | WmEvent::MoveWindow { .. }
            | WmEvent::MoveWindowV2 { .. }
            | WmEvent::ChangeFloatingMode { .. }
            | WmEvent::ActiveWindowV2 { .. }
            | WmEvent::Fullscreen { .. }
    )
}

/// The bridge loop: subscribe → snapshot → apply events, resynchronising
/// when asked, reconnecting with backoff. Ends when the hub is dropped.
pub(super) fn run_loop(
    weak: &Weak<Inner>,
    adapter: &dyn CompositorAdapter,
    stop_rx: &Receiver<()>,
) {
    let mut backoff = BACKOFF_START;
    loop {
        let Some(inner) = weak.upgrade() else { return };
        if inner.stopped() {
            return;
        }
        let ready = adapter.subscribe().and_then(|stream| {
            *lock(&inner.waker) = stream.injector();
            let snapshot = adapter.snapshot()?;
            Ok((stream, snapshot))
        });
        match ready {
            Ok((stream, snapshot)) => {
                backoff = BACKOFF_START;
                apply_snapshot(&inner, snapshot);
                drop(inner);
                let ended = pump(weak, adapter, &stream);
                if let Some(inner) = weak.upgrade() {
                    *lock(&inner.waker) = None;
                    if !ended {
                        set_unavailable(&inner);
                    }
                }
                if ended {
                    return;
                }
            }
            Err(e) => {
                tracing::debug!(%e, ?backoff, "compositor not ready");
                *lock(&inner.waker) = None;
                set_unavailable(&inner);
                drop(inner);
            }
        }
        if stop_within(stop_rx, backoff) {
            return;
        }
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

/// Applies events until the hub is dropped (`true`) or the stream ends
/// (`false`).
fn pump(weak: &Weak<Inner>, adapter: &dyn CompositorAdapter, stream: &EventStream) -> bool {
    let mut geometry_at: Option<Instant> = None;
    let mut titles_at: Option<Instant> = None;
    let mut last_titles = Instant::now() - TITLE_INTERVAL;
    loop {
        // Block without a timeout unless something is pending.
        let deadline = match (geometry_at, titles_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let wait = deadline.map_or(IDLE_WAIT, |at| at.saturating_duration_since(Instant::now()));
        let Ok(first) = stream.next_timeout(wait) else {
            return false;
        };
        let Some(inner) = weak.upgrade() else {
            return true;
        };
        if inner.stopped() {
            return true;
        }

        let mut other = false; // something besides titles changed
        let mut titles = false;
        let mut resync = false;
        if let Some(first) = first {
            let mut st = inner.state();
            let mut next = Some(first);
            // Drain the burst: Hyprland sends several events per action.
            while let Some(ev) = next {
                if matches!(ev, WmEvent::Disconnected) {
                    st.available = false;
                    other = true;
                }
                if moves_windows(&ev) {
                    geometry_at = Some(Instant::now() + GEOMETRY_DEBOUNCE);
                }
                let changes = st.wm.apply(&ev);
                if !changes.is_empty() {
                    if matches!(ev, WmEvent::WindowTitleV2 { .. }) {
                        titles = true;
                    } else {
                        other = true;
                    }
                    st.note(&changes);
                }
                resync |= st.wm.take_resync();
                next = stream.try_next().ok().flatten();
            }
        }

        let now = Instant::now();
        if resync || geometry_at.is_some_and(|at| at <= now) {
            geometry_at = None;
            // Socket round trips: not under the lock.
            match adapter.snapshot() {
                Ok(snapshot) => {
                    apply_snapshot(&inner, snapshot);
                    other = false;
                    titles = false;
                    titles_at = None;
                    last_titles = now;
                }
                Err(e) => tracing::debug!(%e, "resnapshot failed"),
            }
        }
        if titles && !other {
            // Title storm (terminals, browsers): at most one patch per interval.
            let due = last_titles + TITLE_INTERVAL;
            if due > now {
                titles_at = Some(titles_at.map_or(due, |t| t.min(due)));
            } else {
                other = true;
            }
        }
        if titles_at.is_some_and(|at| at <= now) {
            other = true;
        }
        if other {
            titles_at = None;
            last_titles = now;
            let pinned = inner.pinned();
            inner.state().sync_wm(&inner.sink, &pinned);
        }
    }
}
