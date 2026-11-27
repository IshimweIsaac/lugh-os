//! `Services.display` — backlight brightness and night light.
//!
//! State: `brightnessAvailable`, `brightness` (0..1), `nightLight`,
//! `nightLightAvailable`. Methods: `setBrightness(v)`, `setNightLight(on)`,
//! `refresh()`.
//!
//! Brightness is read from `/sys/class/backlight/*` and written through
//! logind (`Session.SetBrightness`), so no privileges or udev rules are
//! needed. A slider drag is coalesced to ≤ 60 writes/s, last value wins, and
//! our own writes are not echoed back while dragging. sysfs has no change
//! signal we could wait on without polling, so external changes (brightness
//! keys) are picked up on `refresh()`, which the OSD calls when the key is
//! pressed.
//!
//! Night light is `hyprsunset` (4000 K) run as a child we own and reap; when
//! the binary is not installed the toggle is hidden.

mod sys;
#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::power::bus::Published;
use super::{CallError, Context, Service, args};

const NAME: &str = "display";
/// Never go fully dark: the user must be able to see the slider.
const MIN_BRIGHTNESS: f64 = 0.05;
/// ≤ 60 writes per second.
const WRITE_INTERVAL: Duration = Duration::from_millis(16);
/// Quiet time after our last write before the real value is confirmed.
const CONFIRM_DELAY: Duration = Duration::from_millis(200);
const NIGHT_LIGHT_BIN: &str = "hyprsunset";
const NIGHT_LIGHT_KELVIN: &str = "4000";

/// One `/sys/class/backlight` device.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Backlight {
    name: String,
    /// sysfs `type`: `firmware`, `platform` or `raw`.
    kind: String,
    max: u32,
}

/// The device to drive: firmware, else platform, else the first by name.
fn pick_backlight(mut all: Vec<Backlight>) -> Option<Backlight> {
    all.retain(|b| b.max > 0);
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let rank = |b: &Backlight| match b.kind.as_str() {
        "firmware" => 0,
        "platform" => 1,
        _ => 2,
    };
    all.into_iter().min_by_key(rank)
}

/// `raw / max` as 0..1, rounded to 4 decimals (stable JSON, no float noise).
fn fraction(raw: u32, max: u32) -> f64 {
    if max == 0 {
        return 0.0;
    }
    let f = f64::from(raw.min(max)) / f64::from(max);
    (f * 10_000.0).round() / 10_000.0
}

/// The raw value for a 0..1 request, clamped to 5 %..100 %.
fn target_raw(v: f64, max: u32) -> u32 {
    let v = if v.is_finite() { v } else { 1.0 };
    let v = v.clamp(MIN_BRIGHTNESS, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let raw = (v * f64::from(max)).round() as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let floor = (MIN_BRIGHTNESS * f64::from(max)).ceil() as u32;
    raw.clamp(floor.min(max), max)
}

/// First `name` in the `PATH`-style `path_var` that `is_exec` accepts.
fn find_in_path(path_var: &OsStr, name: &str, is_exec: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|p| is_exec(p))
}

/// What the engine needs from the system.
trait DisplayIo {
    fn backlights(&mut self) -> Vec<Backlight>;
    fn read_raw(&mut self, name: &str) -> Option<u32>;
    async fn write_raw(&mut self, name: &str, raw: u32) -> Result<(), String>;
    fn night_light_available(&mut self) -> bool;
    async fn night_start(&mut self) -> Result<(), String>;
    /// Stops and reaps the night-light process, if any.
    async fn night_stop(&mut self);
    /// Resolves when the night-light process exits on its own (reaped);
    /// never resolves while there is none.
    async fn night_exited(&mut self);
}

#[derive(Debug)]
struct Engine<I> {
    io: I,
    published: Arc<Published>,
    backlight: Option<Backlight>,
    /// Latest requested brightness not yet written.
    pending: Option<f64>,
    next_write: Instant,
    confirm_at: Option<Instant>,
    night_on: bool,
}

impl<I: DisplayIo> Engine<I> {
    fn new(io: I, published: Arc<Published>) -> Self {
        Self {
            io,
            published,
            backlight: None,
            pending: None,
            next_write: Instant::now(),
            confirm_at: None,
            night_on: false,
        }
    }

    /// Full state read from the system.
    fn read_state(&mut self) -> Value {
        self.backlight = pick_backlight(self.io.backlights());
        let raw = self
            .backlight
            .as_ref()
            .and_then(|b| self.io.read_raw(&b.name).map(|raw| fraction(raw, b.max)));
        let mut state = json!({
            "brightnessAvailable": raw.is_some(),
            "nightLight": self.night_on,
            "nightLightAvailable": self.io.night_light_available(),
        });
        // An unreadable backlight keeps the last known value.
        if let (Some(v), Some(map)) = (raw, state.as_object_mut()) {
            map.insert("brightness".into(), json!(v));
        }
        state
    }

    fn refresh(&mut self) {
        let mut state = self.read_state();
        // While our own writes are in flight the UI is ahead of sysfs: the
        // confirmation that follows them reports the brightness.
        if (self.pending.is_some() || self.confirm_at.is_some())
            && let Some(map) = state.as_object_mut()
        {
            map.remove("brightness");
        }
        self.published.publish(state);
    }

    fn set_brightness(&mut self, v: f64) {
        if self.backlight.is_none() {
            self.published.resend(&["brightness"]);
            return;
        }
        self.pending = Some(v);
    }

    /// Writes the latest requested value.
    async fn write(&mut self) {
        let (Some(v), Some(b)) = (self.pending.take(), self.backlight.clone()) else {
            return;
        };
        let raw = target_raw(v, b.max);
        let result = self.io.write_raw(&b.name, raw).await;
        let now = Instant::now();
        self.next_write = now + WRITE_INTERVAL;
        match result {
            Ok(()) => {
                // The UI already shows it (optimistic slider): no echo.
                self.published
                    .set_silent("brightness", json!(fraction(raw, b.max)));
                self.confirm_at = Some(now + CONFIRM_DELAY);
            }
            Err(e) => {
                tracing::warn!(%e, device = %b.name, "could not set the brightness");
                // The UI moved optimistically: report the real value.
                self.confirm_at = None;
                self.refresh();
                self.published.resend(&["brightness"]);
            }
        }
    }

    /// Reports what the backlight really is after our writes settled.
    fn confirm(&mut self) {
        self.confirm_at = None;
        self.refresh();
    }

    async fn set_night_light(&mut self, on: bool) {
        if on && !self.night_on {
            if !self.io.night_light_available() {
                tracing::debug!("night light requested but {NIGHT_LIGHT_BIN} is not installed");
            } else if let Err(e) = self.io.night_start().await {
                tracing::warn!(%e, "could not start {NIGHT_LIGHT_BIN}");
            } else {
                self.night_on = true;
            }
        } else if !on && self.night_on {
            self.io.night_stop().await;
            self.night_on = false;
        }
        if self.night_on == on {
            self.refresh();
        } else {
            // The UI switched optimistically: put it back.
            self.refresh();
            self.published.resend(&["nightLight"]);
        }
    }

    fn night_gone(&mut self) {
        tracing::info!("{NIGHT_LIGHT_BIN} exited");
        self.night_on = false;
        self.refresh();
    }
}

#[derive(Debug)]
enum Cmd {
    SetBrightness(f64),
    SetNightLight(bool),
    Refresh,
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn run<I: DisplayIo>(mut engine: Engine<I>, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    loop {
        let write_at = engine.pending.map(|_| engine.next_write);
        let confirm_at = engine.confirm_at.filter(|_| engine.pending.is_none());
        let night_on = engine.night_on;
        tokio::select! {
            // Commands first: a burst collapses into its last value before
            // anything is written.
            biased;
            cmd = rx.recv() => match cmd {
                Some(Cmd::SetBrightness(v)) => engine.set_brightness(v),
                Some(Cmd::SetNightLight(on)) => engine.set_night_light(on).await,
                Some(Cmd::Refresh) => engine.refresh(),
                None => {
                    engine.io.night_stop().await;
                    return;
                }
            },
            () = sleep_until(write_at), if write_at.is_some() => engine.write().await,
            () = sleep_until(confirm_at), if confirm_at.is_some() => engine.confirm(),
            () = engine.io.night_exited(), if night_on => engine.night_gone(),
        }
    }
}

#[derive(Debug)]
struct Display {
    published: Arc<Published>,
    tx: mpsc::UnboundedSender<Cmd>,
}

impl Service for Display {
    fn name(&self) -> &'static str {
        NAME
    }
    fn state(&self) -> Value {
        self.published.state()
    }
    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        let cmd = match method {
            "setBrightness" => {
                let v = args::f64(a, 0)?;
                if !v.is_finite() {
                    return Err(CallError::BadArgs("brightness must be a number".into()));
                }
                Cmd::SetBrightness(v)
            }
            "setNightLight" => Cmd::SetNightLight(args::bool(a, 0)?),
            "refresh" => Cmd::Refresh,
            other => return Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        };
        self.tx
            .send(cmd)
            .map_err(|_| CallError::Failed("display service stopped".into()))?;
        Ok(Value::Null)
    }
}

fn initial_state() -> Value {
    json!({
        "brightnessAvailable": false,
        "brightness": 1.0,
        "nightLight": false,
        "nightLightAvailable": false,
    })
}

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let published = Arc::new(Published::new(NAME, ctx.sink.clone(), initial_state()));
    let mut engine = Engine::new(sys::SysIo::new(), Arc::clone(&published));
    // Two tiny sysfs reads and a PATH lookup: the first snapshot is right.
    let first = engine.read_state();
    if let Some(map) = first.as_object() {
        for (k, v) in map {
            published.set_silent(k, v.clone());
        }
    }
    let (tx, rx) = mpsc::unbounded_channel();
    ctx.runtime.spawn(run(engine, rx));
    Box::new(Display { published, tx })
}
