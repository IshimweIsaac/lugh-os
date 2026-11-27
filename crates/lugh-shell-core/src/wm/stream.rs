//! [`EventStream`]: the event channel an adapter hands to the shell.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;

use super::WmEvent;

/// A stream of [`WmEvent`]s, fed by a background reader thread.
///
/// It is an [`Iterator`] that blocks for the next event and ends when the
/// adapter gives up (it reconnects on its own first). Dropping the stream
/// stops the reader thread at once (its blocking read is interrupted).
pub struct EventStream {
    rx: Receiver<WmEvent>,
    stop: Arc<AtomicBool>,
    injector: Option<Sender<WmEvent>>,
    on_drop: Option<Box<dyn FnOnce() + Send>>,
}

impl fmt::Debug for EventStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventStream").finish_non_exhaustive()
    }
}

impl EventStream {
    /// Builds a stream from a channel; `stop` is raised when the stream is
    /// dropped so the producer can exit. For adapter implementations.
    pub fn new(rx: Receiver<WmEvent>, stop: Arc<AtomicBool>) -> Self {
        Self {
            rx,
            stop,
            injector: None,
            on_drop: None,
        }
    }

    /// Keeps a sender of the stream's own channel so
    /// [`injector`](Self::injector) can hand it out. For adapter
    /// implementations.
    #[must_use]
    pub fn with_injector(mut self, tx: Sender<WmEvent>) -> Self {
        self.injector = Some(tx);
        self
    }

    /// Runs `f` when the stream is dropped, after `stop` is raised (e.g. to
    /// shut the socket down so a blocked reader returns). For adapter
    /// implementations.
    #[must_use]
    pub fn with_on_drop(mut self, f: impl FnOnce() + Send + 'static) -> Self {
        self.on_drop = Some(Box::new(f));
        self
    }

    /// A sender into this stream, to wake a thread blocked on it from
    /// elsewhere (send any event, e.g. [`WmEvent::Unknown`]). `None` when the
    /// adapter did not provide one.
    pub fn injector(&self) -> Option<Sender<WmEvent>> {
        self.injector.clone()
    }

    /// Returns the next event if one is queued, without blocking. `Ok(None)`
    /// means nothing is queued; `Err(())` that the stream has ended.
    #[allow(clippy::result_unit_err)]
    pub fn try_next(&self) -> Result<Option<WmEvent>, ()> {
        match self.rx.try_recv() {
            Ok(ev) => Ok(Some(ev)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }

    /// Waits up to `timeout` for the next event. `Ok(None)` on timeout;
    /// `Err(())` when the stream has ended.
    #[allow(clippy::result_unit_err)]
    pub fn next_timeout(&self, timeout: Duration) -> Result<Option<WmEvent>, ()> {
        match self.rx.recv_timeout(timeout) {
            Ok(ev) => Ok(Some(ev)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(()),
        }
    }
}

impl Iterator for EventStream {
    type Item = WmEvent;

    fn next(&mut self) -> Option<WmEvent> {
        self.rx.recv().ok()
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(f) = self.on_drop.take() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_ends_and_signals_stop() {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stream = EventStream::new(rx, Arc::clone(&stop));
        tx.send(WmEvent::ConfigReloaded).ok();
        assert_eq!(stream.try_next(), Ok(Some(WmEvent::ConfigReloaded)));
        assert_eq!(stream.try_next(), Ok(None));
        drop(tx);
        assert_eq!(stream.next_timeout(Duration::from_millis(10)), Err(()));
        drop(stream);
        assert!(stop.load(Ordering::Relaxed));
    }
}
