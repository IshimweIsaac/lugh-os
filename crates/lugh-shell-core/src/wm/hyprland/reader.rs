//! [`EventReader`]: the background thread reading `.socket2.sock`.

use std::io::{BufRead, BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::parse_event;
use crate::wm::WmEvent;

/// Longest accepted event line; longer lines are dropped.
const MAX_EVENT_LINE: usize = 64 * 1024;
/// Longest slice the event reader sleeps while waiting to reconnect, so a
/// dropped stream ends the thread quickly.
const POLL: Duration = Duration::from_millis(200);
const BACKOFF_START: Duration = Duration::from_millis(100);
const BACKOFF_MAX: Duration = Duration::from_secs(5);

/// Background reader of `.socket2.sock`.
pub(super) struct EventReader {
    pub(super) path: PathBuf,
    pub(super) tx: Sender<WmEvent>,
    pub(super) stop: Arc<AtomicBool>,
    /// The socket being read, for the stream's drop hook to shut down.
    pub(super) current: Arc<Mutex<Option<UnixStream>>>,
}

enum ReadEnd {
    /// The stream was dropped (or asked to stop).
    Stopped,
    /// The socket closed or failed; reconnect.
    Lost,
}

impl EventReader {
    pub(super) fn run(self, first: UnixStream) {
        let mut stream = first;
        loop {
            match self.read_lines(stream) {
                ReadEnd::Stopped => return,
                ReadEnd::Lost => {}
            }
            self.set_current(None);
            tracing::warn!(path = %self.path.display(), "Hyprland event socket lost, reconnecting");
            if self.tx.send(WmEvent::Disconnected).is_err() {
                return;
            }
            match self.reconnect() {
                Some(s) => {
                    self.set_current(s.try_clone().ok());
                    if self.stopped() {
                        return;
                    }
                    stream = s;
                    if self.tx.send(WmEvent::Reconnected).is_err() {
                        return;
                    }
                }
                None => return,
            }
        }
    }

    fn set_current(&self, stream: Option<UnixStream>) {
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = stream;
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Reconnects with exponential backoff; `None` once stopped.
    fn reconnect(&self) -> Option<UnixStream> {
        let mut delay = BACKOFF_START;
        loop {
            // Sleep in short slices so a dropped stream ends the thread quickly.
            let mut slept = Duration::ZERO;
            while slept < delay {
                if self.stopped() {
                    return None;
                }
                let step = POLL.min(delay - slept);
                std::thread::sleep(step);
                slept += step;
            }
            match UnixStream::connect(&self.path) {
                Ok(s) => {
                    tracing::info!("Hyprland event socket reconnected");
                    return Some(s);
                }
                Err(e) => tracing::debug!(error = %e, ?delay, "Hyprland event socket unavailable"),
            }
            delay = (delay * 2).min(BACKOFF_MAX);
        }
    }

    fn read_lines(&self, stream: UnixStream) -> ReadEnd {
        let mut reader = BufReader::with_capacity(8 * 1024, stream);
        let mut line = Vec::with_capacity(256);
        let mut skipping = false;
        loop {
            if self.stopped() {
                return ReadEnd::Stopped;
            }
            let chunk = match reader.fill_buf() {
                Ok([]) if self.stopped() => return ReadEnd::Stopped,
                Ok([]) => return ReadEnd::Lost,
                Ok(chunk) => chunk,
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "reading Hyprland events failed");
                    return ReadEnd::Lost;
                }
            };
            let (used, complete) = match chunk.iter().position(|&b| b == b'\n') {
                Some(i) => {
                    if !skipping {
                        line.extend_from_slice(&chunk[..i]);
                    }
                    (i + 1, true)
                }
                None => {
                    if !skipping {
                        line.extend_from_slice(chunk);
                    }
                    (chunk.len(), false)
                }
            };
            reader.consume(used);
            if complete {
                if !skipping && !line.is_empty() {
                    let ev = parse_event(&String::from_utf8_lossy(&line));
                    if let WmEvent::Unknown { name, .. } = &ev {
                        tracing::trace!(event = %name, "unhandled Hyprland event");
                    }
                    if self.tx.send(ev).is_err() {
                        return ReadEnd::Stopped;
                    }
                }
                line.clear();
                skipping = false;
            } else if line.len() > MAX_EVENT_LINE {
                tracing::warn!("dropping an over-long Hyprland event line");
                line.clear();
                skipping = true;
            }
        }
    }
}
