//! A fake Hyprland serving `.socket.sock` and `.socket2.sock` from a
//! temporary directory.

use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lugh_shell_core::wm::hyprland::{EVENT_SOCKET, HyprlandAdapter, REQUEST_SOCKET};

/// Requests received so far, in order.
pub(crate) type Requests = Arc<Mutex<Vec<String>>>;

/// Serves the request socket in `dir` like Hyprland: one read of the
/// request, one reply from `reply`, close.
pub(crate) fn serve(dir: &Path, reply: impl Fn(&str) -> String + Send + 'static) -> Requests {
    let listener = UnixListener::bind(dir.join(REQUEST_SOCKET)).unwrap();
    let requests = Requests::default();
    let log = Arc::clone(&requests);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).into_owned();
            let answer = reply(&request);
            log.lock().unwrap().push(request);
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    requests
}

const CLIENTS: &str = include_str!("../../src/wm/hyprland/fixtures/clients-0.50.json");
const WORKSPACES: &str = include_str!("../../src/wm/hyprland/fixtures/workspaces-0.50.json");
const MONITORS: &str = include_str!("../../src/wm/hyprland/fixtures/monitors-0.50.json");
const ACTIVE_WINDOW: &str = include_str!("../../src/wm/hyprland/fixtures/activewindow-0.50.json");
const ACTIVE_WORKSPACE: &str =
    include_str!("../../src/wm/hyprland/fixtures/activeworkspace-0.50.json");
pub(crate) const EVENT_LOG: &str = include_str!("../../src/wm/hyprland/fixtures/events-0.50.log");

pub(crate) const WAIT: Duration = Duration::from_secs(3);

pub(crate) enum EventCmd {
    Line(String),
    /// Close the event connection and accept the next one.
    Drop,
    /// Report whether the client closed its end.
    ExpectClosed(Sender<bool>),
}

pub(crate) struct FakeHyprland {
    dir: tempfile::TempDir,
    requests: Requests,
    pub(crate) events: Sender<EventCmd>,
}

fn reply_to(request: &str) -> String {
    let one = |cmd: &str| -> String {
        if cmd.contains("0xdead") || cmd.starts_with("dispatch bogus") {
            "No such window found".into()
        } else {
            "ok".into()
        }
    };
    match request {
        "j/clients" => CLIENTS.into(),
        "j/workspaces" => WORKSPACES.into(),
        "j/monitors" => MONITORS.into(),
        "j/activewindow" => ACTIVE_WINDOW.into(),
        "j/activeworkspace" => ACTIVE_WORKSPACE.into(),
        r if r.starts_with("[[BATCH]]") => r["[[BATCH]]".len()..]
            .split(';')
            .map(one)
            .collect::<Vec<_>>()
            .join("\n\n"),
        r => one(r),
    }
}

impl FakeHyprland {
    pub(crate) fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let requests = serve(dir.path(), reply_to);

        let ev_listener = UnixListener::bind(dir.path().join(EVENT_SOCKET)).unwrap();
        let (tx, rx) = mpsc::channel::<EventCmd>();
        std::thread::spawn(move || {
            let Ok((mut conn, _)) = ev_listener.accept() else {
                return;
            };
            for cmd in rx {
                match cmd {
                    EventCmd::Line(line) => {
                        let _ = conn.write_all(line.as_bytes());
                    }
                    EventCmd::Drop => {
                        drop(conn);
                        let Ok((next, _)) = ev_listener.accept() else {
                            return;
                        };
                        conn = next;
                    }
                    EventCmd::ExpectClosed(reply) => {
                        conn.set_read_timeout(Some(WAIT)).unwrap();
                        let mut b = [0u8; 1];
                        let _ = reply.send(matches!(conn.read(&mut b), Ok(0)));
                    }
                }
            }
        });

        Self {
            dir,
            requests,
            events: tx,
        }
    }

    pub(crate) fn adapter(&self) -> HyprlandAdapter {
        HyprlandAdapter::with_socket_dir(self.dir.path())
    }

    pub(crate) fn send(&self, text: &str) {
        self.events.send(EventCmd::Line(text.to_owned())).unwrap();
    }

    pub(crate) fn take_requests(&self) -> Vec<String> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}
