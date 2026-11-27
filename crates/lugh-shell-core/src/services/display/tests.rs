use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::services::Sink;

fn bl(name: &str, kind: &str, max: u32) -> Backlight {
    Backlight {
        name: name.into(),
        kind: kind.into(),
        max,
    }
}

#[test]
fn picks_firmware_then_platform_then_first() {
    let pick = |v: Vec<Backlight>| pick_backlight(v).map(|b| b.name);
    assert_eq!(pick(vec![]), None);
    assert_eq!(
        pick(vec![bl("intel_backlight", "raw", 60000)]).as_deref(),
        Some("intel_backlight")
    );
    assert_eq!(
        pick(vec![
            bl("nvidia_0", "raw", 100),
            bl("intel_backlight", "raw", 60000),
            bl("thinkpad_screen", "platform", 15),
            bl("acpi_video0", "firmware", 10),
        ])
        .as_deref(),
        Some("acpi_video0")
    );
    assert_eq!(
        pick(vec![
            bl("z_raw", "raw", 100),
            bl("ideapad", "platform", 15),
            bl("a_raw", "raw", 100)
        ])
        .as_deref(),
        Some("ideapad")
    );
    assert_eq!(
        pick(vec![bl("b", "raw", 100), bl("a", "raw", 100)]).as_deref(),
        Some("a")
    );
    // A device that cannot be driven is skipped.
    assert_eq!(
        pick(vec![bl("broken", "firmware", 0), bl("ok", "raw", 255)]).as_deref(),
        Some("ok")
    );
}

#[test]
fn converts_between_fraction_and_raw() {
    assert!((fraction(10801, 60000) - 0.18).abs() < 1e-9);
    assert!((fraction(255, 255) - 1.0).abs() < f64::EPSILON);
    assert!((fraction(300, 255) - 1.0).abs() < f64::EPSILON);
    assert!(fraction(5, 0).abs() < f64::EPSILON);
    assert_eq!(target_raw(0.7, 60000), 42000);
    assert_eq!(target_raw(1.7, 60000), 60000);
    // Never below 5 %, even on coarse devices.
    assert_eq!(target_raw(0.0, 60000), 3000);
    assert_eq!(target_raw(-1.0, 255), 13);
    assert_eq!(target_raw(0.01, 10), 1);
    assert_eq!(target_raw(0.0, 1), 1);
    assert_eq!(target_raw(f64::NAN, 100), 100);
}

#[test]
fn finds_a_binary_on_the_path() {
    let exists = |p: &Path| p == Path::new("/usr/bin/hyprsunset");
    assert_eq!(
        find_in_path(OsStr::new("/bin::/usr/bin:/opt"), "hyprsunset", exists),
        Some(PathBuf::from("/usr/bin/hyprsunset"))
    );
    assert_eq!(
        find_in_path(OsStr::new("/bin:/opt"), "hyprsunset", exists),
        None
    );
    assert_eq!(find_in_path(OsStr::new(""), "hyprsunset", |_| true), None);
}

#[derive(Debug)]
struct Fake {
    devices: Vec<Backlight>,
    raw: u32,
    writes: Vec<u32>,
    write_fails: bool,
    night_available: bool,
    night_running: bool,
    night_starts: u32,
}

#[derive(Debug, Clone)]
struct FakeIo {
    s: Arc<Mutex<Fake>>,
    exited: Arc<tokio::sync::Notify>,
}

impl FakeIo {
    fn new(devices: Vec<Backlight>, raw: u32) -> Self {
        Self {
            s: Arc::new(Mutex::new(Fake {
                devices,
                raw,
                writes: Vec::new(),
                write_fails: false,
                night_available: false,
                night_running: false,
                night_starts: 0,
            })),
            exited: Arc::default(),
        }
    }
    fn with<T>(&self, f: impl FnOnce(&mut Fake) -> T) -> T {
        let mut guard = self
            .s
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }
}

impl DisplayIo for FakeIo {
    fn backlights(&mut self) -> Vec<Backlight> {
        self.with(|s| s.devices.clone())
    }
    fn read_raw(&mut self, _name: &str) -> Option<u32> {
        self.with(|s| Some(s.raw))
    }
    async fn write_raw(&mut self, _name: &str, raw: u32) -> Result<(), String> {
        self.with(|s| {
            if s.write_fails {
                return Err("denied".to_owned());
            }
            s.raw = raw;
            s.writes.push(raw);
            Ok(())
        })
    }
    fn night_light_available(&mut self) -> bool {
        self.with(|s| s.night_available)
    }
    async fn night_start(&mut self) -> Result<(), String> {
        self.with(|s| {
            s.night_running = true;
            s.night_starts += 1;
        });
        Ok(())
    }
    async fn night_stop(&mut self) {
        self.with(|s| s.night_running = false);
    }
    async fn night_exited(&mut self) {
        self.exited.notified().await;
        self.with(|s| s.night_running = false);
    }
}

type Patches = Arc<Mutex<Vec<Value>>>;

struct Rig {
    io: FakeIo,
    tx: mpsc::UnboundedSender<Cmd>,
    published: Arc<Published>,
    patches: Patches,
}

impl Rig {
    fn start(io: FakeIo) -> Self {
        let patches: Patches = Arc::default();
        let p2 = Arc::clone(&patches);
        let sink = Sink::new(move |e| {
            if let Ok(mut v) = p2.lock() {
                v.push(e.to_json()["d"].clone());
            }
        });
        let published = Arc::new(Published::new(NAME, sink, initial_state()));
        let mut engine = Engine::new(io.clone(), Arc::clone(&published));
        engine.refresh();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(run(engine, rx));
        let rig = Self {
            io,
            tx,
            published,
            patches,
        };
        rig.take();
        rig
    }
    fn send(&self, cmd: Cmd) {
        assert!(self.tx.send(cmd).is_ok());
    }
    fn take(&self) -> Vec<Value> {
        self.patches
            .lock()
            .map(|mut v| std::mem::take(&mut *v))
            .unwrap_or_default()
    }
    async fn settle(&self) {
        tokio::time::sleep(CONFIRM_DELAY + Duration::from_millis(150)).await;
    }
}

fn laptop() -> FakeIo {
    FakeIo::new(vec![bl("intel_backlight", "raw", 1000)], 700)
}

#[tokio::test]
async fn first_state_reads_the_backlight() {
    let rig = Rig::start(laptop());
    assert_eq!(
        rig.published.state(),
        json!({
            "brightnessAvailable": true,
            "brightness": 0.7,
            "nightLight": false,
            "nightLightAvailable": false,
        })
    );
    let none = Rig::start(FakeIo::new(vec![], 0));
    assert_eq!(none.published.state(), initial_state());
    // Without a backlight a request only restores the UI.
    none.send(Cmd::SetBrightness(0.3));
    none.settle().await;
    assert_eq!(none.take(), vec![json!({ "brightness": 1.0 })]);
    assert!(none.io.with(|s| s.writes.is_empty()));
}

#[tokio::test]
async fn a_drag_burst_is_one_write_and_is_not_echoed() {
    let rig = Rig::start(laptop());
    for i in 0..40 {
        rig.send(Cmd::SetBrightness(0.30 + f64::from(i) * 0.01));
    }
    rig.settle().await;
    assert_eq!(rig.io.with(|s| s.writes.clone()), [690]);
    // The UI already shows 0.69: nothing to tell it.
    assert!(rig.take().is_empty());
    assert_eq!(rig.published.state()["brightness"], json!(0.69));

    // Spaced requests are all written, never faster than 60/s, and the
    // 5 % floor applies.
    let t0 = Instant::now();
    rig.send(Cmd::SetBrightness(0.5));
    tokio::time::sleep(Duration::from_millis(3)).await;
    rig.send(Cmd::SetBrightness(0.0));
    rig.settle().await;
    assert_eq!(rig.io.with(|s| s.writes.clone()), [690, 500, 50]);
    assert!(t0.elapsed() >= WRITE_INTERVAL);
    assert!(rig.take().is_empty());
    assert_eq!(rig.published.state()["brightness"], json!(0.05));
}

#[tokio::test]
async fn refresh_reports_external_changes_and_failed_writes_restore_the_ui() {
    let rig = Rig::start(laptop());
    rig.io.with(|s| s.raw = 400);
    rig.send(Cmd::Refresh);
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "brightness": 0.4 })]);
    rig.send(Cmd::Refresh);
    rig.settle().await;
    assert!(rig.take().is_empty());

    rig.io.with(|s| s.write_fails = true);
    rig.send(Cmd::SetBrightness(0.9));
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "brightness": 0.4 })]);

    // The panel disappears (e.g. dock-only): state, not an error.
    rig.io.with(|s| s.devices.clear());
    rig.send(Cmd::Refresh);
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "brightnessAvailable": false })]);
}

#[tokio::test]
async fn night_light_follows_the_child_process() {
    let rig = Rig::start(laptop());
    // Not installed: the request is refused and the UI is put back.
    rig.send(Cmd::SetNightLight(true));
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "nightLight": false })]);
    assert_eq!(rig.io.with(|s| s.night_starts), 0);

    rig.io.with(|s| s.night_available = true);
    rig.send(Cmd::Refresh);
    rig.send(Cmd::SetNightLight(true));
    rig.send(Cmd::SetNightLight(true));
    rig.settle().await;
    assert_eq!(
        rig.take(),
        vec![
            json!({ "nightLightAvailable": true }),
            json!({ "nightLight": true })
        ]
    );
    assert_eq!(
        rig.io.with(|s| (s.night_starts, s.night_running)),
        (1, true)
    );

    rig.send(Cmd::SetNightLight(false));
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "nightLight": false })]);
    assert!(!rig.io.with(|s| s.night_running));

    // The process dies on its own: the toggle goes off.
    rig.send(Cmd::SetNightLight(true));
    rig.settle().await;
    rig.take();
    rig.io.exited.notify_one();
    rig.settle().await;
    assert_eq!(rig.take(), vec![json!({ "nightLight": false })]);
}

#[test]
fn call_validates_arguments() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let svc = Display {
        published: Arc::new(Published::new(NAME, Sink::new(|_| {}), initial_state())),
        tx,
    };
    assert_eq!(svc.name(), "display");
    assert!(svc.call("setBrightness", &[json!(0.4)]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::SetBrightness(v)) if (v - 0.4).abs() < 1e-9));
    assert!(svc.call("setNightLight", &[json!(true)]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::SetNightLight(true))));
    assert!(svc.call("refresh", &[]).is_ok());
    assert!(matches!(rx.try_recv(), Ok(Cmd::Refresh)));
    assert!(matches!(
        svc.call("setBrightness", &[json!("bright")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("zoom", &[]),
        Err(CallError::UnknownMethod(_))
    ));
}
