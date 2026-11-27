//! The fake Hyprland, the event recorder and the service rig shared by the
//! desktop tests.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use lugh_shell_core::config::DesktopConfig;
use lugh_shell_core::launch::NoScopes;
use lugh_shell_core::launcher::{AppIndex, History, Launcher, Locale};
use lugh_shell_core::services::wm::{DesktopParts, start_desktop};
use lugh_shell_core::services::{CallError, Context, Service, Sink};
use lugh_shell_core::wm::CompositorAdapter;
use lugh_shell_core::wm::hyprland::{EVENT_SOCKET, HyprlandAdapter, REQUEST_SOCKET};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(5);

pub(crate) enum EventCmd {
    Line(String),
    /// Close the event connection and accept the next one.
    Drop,
}

/// A Hyprland whose `j/…` answers the test can change.
pub(crate) struct Fake {
    dir: tempfile::TempDir,
    replies: Arc<Mutex<HashMap<&'static str, String>>>,
    requests: Arc<Mutex<Vec<String>>>,
    pub(crate) events: Sender<EventCmd>,
}

pub(crate) fn client(
    addr: &str,
    class: &str,
    title: &str,
    ws: (i64, &str),
    rect: [i32; 4],
) -> Value {
    json!({
        "address": addr, "mapped": true, "hidden": false,
        "at": [rect[0], rect[1]], "size": [rect[2], rect[3]],
        "workspace": { "id": ws.0, "name": ws.1 },
        "floating": true, "fullscreen": 0, "pid": 100,
        "class": class, "title": title, "initialClass": class, "initialTitle": title,
    })
}

pub(crate) fn workspace(id: i64, name: &str, windows: u32) -> Value {
    json!({ "id": id, "name": name, "monitor": "eDP-1", "windows": windows })
}

impl Fake {
    pub(crate) fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let replies: Arc<Mutex<HashMap<&'static str, String>>> = Arc::default();
        let requests: Arc<Mutex<Vec<String>>> = Arc::default();

        let listener = UnixListener::bind(dir.path().join(REQUEST_SOCKET)).unwrap();
        let (answers, log) = (Arc::clone(&replies), Arc::clone(&requests));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let reply = answers
                    .lock()
                    .unwrap()
                    .get(request.as_str())
                    .cloned()
                    .unwrap_or_else(|| "ok".into());
                if !request.starts_with("j/") {
                    log.lock().unwrap().push(request);
                }
                let _ = stream.write_all(reply.as_bytes());
            }
        });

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
                }
            }
        });

        let fake = Self {
            dir,
            replies,
            requests,
            events: tx,
        };
        fake.set(
            "j/monitors",
            json!([{ "id": 0, "name": "eDP-1", "description": "", "width": 1920, "height": 1080,
                     "x": 0, "y": 0, "scale": 1.0, "transform": 0, "focused": true,
                     "activeWorkspace": { "id": 1, "name": "1" } }]),
        );
        fake.set("j/activeworkspace", json!({ "id": 1, "name": "1" }));
        fake
    }

    pub(crate) fn set(&self, request: &'static str, reply: Value) {
        self.replies
            .lock()
            .unwrap()
            .insert(request, reply.to_string());
    }

    pub(crate) fn send(&self, line: &str) {
        self.events.send(EventCmd::Line(line.to_owned())).unwrap();
    }

    pub(crate) fn take_requests(&self) -> Vec<String> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }

    /// Waits until `n` non-query requests arrived, then returns them.
    pub(crate) fn requests(&self, n: usize) -> Vec<String> {
        let deadline = Instant::now() + WAIT;
        while self.requests.lock().unwrap().len() < n && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.take_requests()
    }
}

/// Everything the services sent, with helpers to wait for a patch.
#[derive(Clone, Default)]
pub(crate) struct Seen(Arc<Mutex<Vec<Value>>>);

impl Seen {
    pub(crate) fn sink(&self) -> Sink {
        let log = Arc::clone(&self.0);
        Sink::new(move |e| log.lock().unwrap().push(e.to_json()))
    }

    pub(crate) fn all(&self) -> Vec<Value> {
        self.0.lock().unwrap().clone()
    }

    pub(crate) fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    /// Waits for an event matching `pred` and returns it.
    pub(crate) fn wait(&self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(e) = self.all().into_iter().find(|e| pred(e)) {
                return e;
            }
            assert!(
                Instant::now() < deadline,
                "no {what}; got {:#?}",
                self.all()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits for a patch of `service` that carries `key`.
    pub(crate) fn patch(&self, service: &str, key: &str) -> Value {
        self.wait(&format!("{service} patch with {key}"), |e| {
            e["t"] == "patch" && e["s"] == service && !e["d"][key].is_null()
        })["d"]
            .clone()
    }
}

pub(crate) fn write_app(dir: &Path, id: &str, name: &str, exec: &str, extra: &str) {
    let text =
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon={id}\n{extra}");
    std::fs::write(dir.join(format!("{id}.desktop")), text).unwrap();
}

pub(crate) struct Rig {
    pub(crate) seen: Seen,
    services: Vec<Box<dyn Service>>,
    pub(crate) apps: tempfile::TempDir,
    _runtime: tokio::runtime::Runtime,
}

impl Rig {
    pub(crate) fn start(adapter: Option<Arc<dyn CompositorAdapter>>) -> Self {
        let apps = tempfile::tempdir().unwrap();
        let dir = apps.path().join("applications");
        std::fs::create_dir_all(&dir).unwrap();
        write_app(
            &dir,
            "firefox",
            "Firefox",
            "firefox %u",
            "GenericName=Web Browser\nKeywords=internet;web;\n",
        );
        write_app(&dir, "org.codeberg.dnkl.foot", "Terminal", "foot", "");
        write_app(&dir, "vlc", "VLC", "vlc %U", "");
        write_app(&dir, "quick", "Quick", "/bin/true", "");
        write_app(
            &dir,
            "broken",
            "Broken",
            "/nonexistent/lugh-test-binary",
            "",
        );
        write_app(&dir, "hidden", "Hidden", "/bin/true", "NoDisplay=true\n");
        let index = AppIndex::new(vec![dir], Locale::untranslated(), vec!["Lugh".into()]);
        let launcher = Launcher::new(index, History::in_memory());

        let mut config = DesktopConfig::default();
        config.dock.pinned = ["firefox", "not-installed", "org.codeberg.dnkl.foot"]
            .map(String::from)
            .to_vec();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let seen = Seen::default();
        let ctx = Context {
            sink: seen.sink(),
            runtime: runtime.handle().clone(),
            config: Arc::new(RwLock::new(config)),
        };
        let services = start_desktop(
            &ctx,
            DesktopParts {
                adapter,
                launcher,
                scopes: Arc::new(NoScopes),
            },
        );
        Self {
            seen,
            services,
            apps,
            _runtime: runtime,
        }
    }

    pub(crate) fn svc(&self, name: &str) -> &dyn Service {
        self.services
            .iter()
            .find(|s| s.name() == name)
            .unwrap()
            .as_ref()
    }

    pub(crate) fn call(&self, target: &str, args: Value) -> Result<Value, CallError> {
        let (service, method) = target.split_once('.').unwrap();
        self.svc(service).call(method, args.as_array().unwrap())
    }
}

pub(crate) fn ids(rows: &Value, key: &str) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| r[key].as_str().unwrap().to_owned())
        .collect()
}

pub(crate) fn row<'a>(rows: &'a Value, key: &str, id: &str) -> &'a Value {
    rows.as_array()
        .unwrap()
        .iter()
        .find(|r| r[key] == id)
        .unwrap_or_else(|| panic!("no row {id} in {rows}"))
}

pub(crate) fn row_title(rows: &Value, win: &str) -> Option<String> {
    rows.as_array()?.iter().find(|r| r["winId"] == win)?["title"]
        .as_str()
        .map(str::to_owned)
}

pub(crate) fn row_ws(rows: &Value, win: &str) -> Option<i64> {
    rows.as_array()?.iter().find(|r| r["winId"] == win)?["workspace"].as_i64()
}

/// The end-to-end setup: a fake Hyprland with the clients it reports, and
/// the services over it.
pub(crate) struct World {
    pub(crate) fake: Fake,
    pub(crate) rig: Rig,
    clients: Vec<Value>,
}

impl World {
    /// Starts the services once the fake answers with these clients,
    /// workspaces and active window.
    pub(crate) fn start(clients: Vec<Value>, workspaces: Value, active: Value) -> Self {
        let fake = Fake::start();
        fake.set("j/clients", Value::Array(clients.clone()));
        fake.set("j/workspaces", workspaces);
        fake.set("j/activewindow", active);
        let adapter = HyprlandAdapter::with_socket_dir(fake.dir.path());
        let rig = Rig::start(Some(Arc::new(adapter)));
        Self { fake, rig, clients }
    }

    /// Adds a window to `j/clients`, or replaces the one with its address.
    pub(crate) fn set_client(&mut self, client: Value) {
        match self
            .clients
            .iter_mut()
            .find(|c| c["address"] == client["address"])
        {
            Some(c) => *c = client,
            None => self.clients.push(client),
        }
        self.fake
            .set("j/clients", Value::Array(self.clients.clone()));
    }
}
