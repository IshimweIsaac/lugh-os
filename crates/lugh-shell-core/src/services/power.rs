//! `Services.power` — battery (UPower `DisplayDevice`) and power profile
//! (power-profiles-daemon, new and legacy bus names).
//!
//! State: `hasBattery`, `batteryPercent` (int), `charging`, `timeRemaining`
//! (`"3 h 40 min"`, `"25 min"`, `""`), `profile`, `profiles` (`[]` when the
//! daemon is absent). Method: `setProfile(name)`.
//!
//! Signal-driven: `PropertiesChanged` and `NameOwnerChanged` only. The time
//! text is refreshed at most once a minute (UPower re-estimates it far more
//! often than anyone reads it).

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use zbus::Connection;

use super::{CallError, Context, Service, args};

pub(super) mod bus;
mod model;

use bus::Published;
use model::{
    Battery, KNOWN_PROFILES, Profiles, Throttle, battery_view, initial_state, profiles_view,
};

const NAME: &str = "power";
const UPOWER: &str = "org.freedesktop.UPower";
const DISPLAY_DEVICE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEVICE_IFACE: &str = "org.freedesktop.UPower.Device";

/// One power-profiles-daemon flavour: (bus name, object path).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Daemon {
    name: &'static str,
    path: &'static str,
}

/// Tried in order; the interface name equals the bus name for both.
const DAEMONS: [Daemon; 2] = [
    Daemon {
        name: "org.freedesktop.UPower.PowerProfiles",
        path: "/org/freedesktop/UPower/PowerProfiles",
    },
    Daemon {
        name: "net.hadess.PowerProfiles",
        path: "/net/hadess/PowerProfiles",
    },
];

/// What the engine needs from the system. `None` = that daemon is absent.
trait PowerIo {
    async fn battery(&mut self) -> Option<Battery>;
    async fn profiles(&mut self) -> Option<Profiles>;
    async fn set_profile(&mut self, profile: &str) -> Result<(), String>;
}

#[derive(Debug)]
struct Engine<I> {
    io: I,
    throttle: Throttle,
    published: Arc<Published>,
}

impl<I: PowerIo> Engine<I> {
    fn new(io: I, published: Arc<Published>) -> Self {
        Self {
            io,
            throttle: Throttle::default(),
            published,
        }
    }

    async fn refresh_battery(&mut self, now: Instant) {
        let battery = self.io.battery().await.unwrap_or_default();
        let v = self.throttle.reduce(battery_view(&battery), now);
        self.published.publish(json!({
            "hasBattery": v.has_battery,
            "batteryPercent": v.percent,
            "charging": v.charging,
            "timeRemaining": v.time,
        }));
    }

    async fn refresh_profiles(&mut self) {
        let p = self.io.profiles().await;
        self.published.publish(profiles_view(p.as_ref()));
    }

    async fn set_profile(&mut self, profile: &str) {
        if let Err(e) = self.io.set_profile(profile).await {
            tracing::warn!(profile, %e, "could not set the power profile");
            // The UI switched optimistically: put it back.
            self.published.resend(&["profile"]);
        }
    }
}

#[derive(Debug)]
struct SysIo {
    conn: Connection,
    daemon: Option<Daemon>,
}

impl PowerIo for SysIo {
    async fn battery(&mut self) -> Option<Battery> {
        // UPower is bus-activated: asking starts it when installed.
        match bus::get_all(&self.conn, UPOWER, DISPLAY_DEVICE, DEVICE_IFACE).await {
            Ok(p) => Some(Battery::from_props(&p)),
            Err(e) => {
                tracing::debug!(%e, "UPower unavailable");
                None
            }
        }
    }

    async fn profiles(&mut self) -> Option<Profiles> {
        self.daemon = None;
        for d in DAEMONS {
            if !bus::has_owner(&self.conn, d.name).await {
                continue;
            }
            if let Ok(p) = bus::get_all(&self.conn, d.name, d.path, d.name).await {
                self.daemon = Some(d);
                return Some(Profiles::from_props(&p));
            }
        }
        None
    }

    async fn set_profile(&mut self, profile: &str) -> Result<(), String> {
        let d = self.daemon.ok_or("no power-profiles daemon")?;
        bus::set_prop(
            &self.conn,
            d.name,
            d.path,
            d.name,
            "ActiveProfile",
            profile.into(),
        )
        .await
        .map_err(|e| e.to_string())
    }
}

#[derive(Debug)]
enum Cmd {
    SetProfile(String),
}

/// One system-bus session. `Ok(())` = the service was dropped.
async fn session(
    rx: &mut mpsc::UnboundedReceiver<Cmd>,
    published: &Arc<Published>,
) -> zbus::Result<()> {
    let conn = Connection::system().await?;
    let mut rules = vec![
        bus::props_rule(UPOWER, DISPLAY_DEVICE, DEVICE_IFACE)?,
        bus::owner_rule(UPOWER)?,
    ];
    for d in DAEMONS {
        rules.push(bus::props_rule(d.name, d.path, d.name)?);
        rules.push(bus::owner_rule(d.name)?);
    }
    let mut stream = bus::signals(&conn, rules).await?;
    let mut engine = Engine::new(SysIo { conn, daemon: None }, Arc::clone(published));
    engine.refresh_battery(Instant::now()).await;
    engine.refresh_profiles().await;
    loop {
        tokio::select! {
            msg = stream.next() => {
                let Some(msg) = msg else {
                    return Err(zbus::Error::Failure("system bus closed".into()));
                };
                let msg = msg?;
                let about_battery = match bus::owner_change(&msg) {
                    Some((name, _, _)) => name == UPOWER,
                    None => msg.header().path().map(|p| p.as_str()) == Some(DISPLAY_DEVICE),
                };
                if about_battery {
                    engine.refresh_battery(Instant::now()).await;
                } else {
                    engine.refresh_profiles().await;
                }
            }
            cmd = rx.recv() => match cmd {
                Some(Cmd::SetProfile(p)) => engine.set_profile(&p).await,
                None => return Ok(()),
            },
        }
    }
}

async fn run(mut rx: mpsc::UnboundedReceiver<Cmd>, published: Arc<Published>) {
    let mut backoff = Duration::from_secs(1);
    loop {
        match session(&mut rx, &published).await {
            Ok(()) => return,
            Err(e) => tracing::warn!(%e, "power: system bus lost; retrying"),
        }
        published.publish(initial_state());
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(60));
        while let Ok(cmd) = rx.try_recv() {
            tracing::debug!(?cmd, "power: dropped while offline");
            published.resend(&["profile"]);
        }
    }
}

#[derive(Debug)]
struct Power {
    published: Arc<Published>,
    tx: mpsc::UnboundedSender<Cmd>,
}

impl Service for Power {
    fn name(&self) -> &'static str {
        NAME
    }
    fn state(&self) -> Value {
        self.published.state()
    }
    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        match method {
            "setProfile" => {
                let p = args::string(a, 0)?;
                if !KNOWN_PROFILES.contains(&p.as_str()) {
                    return Err(CallError::BadArgs(format!("unknown profile `{p}`")));
                }
                self.tx
                    .send(Cmd::SetProfile(p))
                    .map_err(|_| CallError::Failed("power service stopped".into()))?;
                Ok(Value::Null)
            }
            other => Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        }
    }
}

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let published = Arc::new(Published::new(NAME, ctx.sink.clone(), initial_state()));
    let (tx, rx) = mpsc::unbounded_channel();
    ctx.runtime.spawn(run(rx, Arc::clone(&published)));
    Box::new(Power { published, tx })
}

#[cfg(test)]
mod tests;
