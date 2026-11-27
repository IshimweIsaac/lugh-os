//! Private `dbus-daemon`, sink and D-Bus client helpers.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use futures_util::StreamExt;
use lugh_shell_core::config::DesktopConfig;
use lugh_shell_core::services::{Context, Event, Sink};
use serde_json::Value;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use zbus::zvariant::Value as ZValue;

pub(crate) const N_NAME: &str = "org.freedesktop.Notifications";
pub(crate) const N_PATH: &str = "/org/freedesktop/Notifications";
pub(crate) const S_NAME: &str = "space.lugh.Shell1";
pub(crate) const S_PATH: &str = "/space/lugh/Shell1";
pub(crate) const WAIT: Duration = Duration::from_secs(5);

pub(crate) struct Bus {
    child: Child,
    pub(crate) address: String,
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(crate) fn private_bus() -> Option<Bus> {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--print-address", "--nofork"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut address = String::new();
    let read = child
        .stdout
        .take()
        .map(|out| BufReader::new(out).read_line(&mut address));
    let address = address.trim().to_owned();
    let bus = Bus { child, address };
    (matches!(read, Some(Ok(n)) if n > 0) && !bus.address.is_empty()).then_some(bus)
}

pub(crate) async fn connect(address: &str) -> zbus::Connection {
    zbus::connection::Builder::address(address)
        .expect("bus address")
        .build()
        .await
        .expect("connect to the private bus")
}

pub(crate) fn context() -> (Context, UnboundedReceiver<Value>) {
    let (tx, rx) = unbounded_channel();
    let ctx = Context {
        sink: Sink::new(move |e: Event| {
            let _ = tx.send(e.to_json());
        }),
        runtime: tokio::runtime::Handle::current(),
        config: Arc::new(RwLock::new(DesktopConfig::default())),
    };
    (ctx, rx)
}

pub(crate) async fn next(rx: &mut UnboundedReceiver<Value>) -> Value {
    tokio::time::timeout(WAIT, rx.recv())
        .await
        .expect("an event within 5 s")
        .expect("sink open")
}

pub(crate) async fn wait_for_name(client: &zbus::Connection, name: &'static str) {
    let dbus = zbus::fdo::DBusProxy::new(client).await.expect("dbus proxy");
    let bus_name = zbus::names::BusName::try_from(name).expect("bus name");
    for _ in 0..250 {
        if dbus.name_has_owner(bus_name.clone()).await.unwrap_or(false) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{name} never appeared on the bus");
}

pub(crate) async fn signals(
    client: &zbus::Connection,
    interface: &'static str,
) -> zbus::MessageStream {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(interface)
        .expect("interface")
        .build();
    zbus::MessageStream::for_match_rule(rule, client, Some(16))
        .await
        .expect("match rule")
}

pub(crate) async fn next_signal(stream: &mut zbus::MessageStream) -> zbus::Message {
    tokio::time::timeout(WAIT, stream.next())
        .await
        .expect("a bus signal within 5 s")
        .expect("stream open")
        .expect("valid message")
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn notify(
    client: &zbus::Connection,
    app: &str,
    replaces: u32,
    icon: &str,
    summary: &str,
    body: &str,
    actions: &[&str],
    hints: HashMap<&str, ZValue<'_>>,
) -> u32 {
    client
        .call_method(
            Some(N_NAME),
            N_PATH,
            Some(N_NAME),
            "Notify",
            &(app, replaces, icon, summary, body, actions, hints, -1i32),
        )
        .await
        .expect("Notify")
        .body()
        .deserialize::<u32>()
        .expect("notification id")
}

pub(crate) async fn shell_call<B>(client: &zbus::Connection, method: &str, body: &B)
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    client
        .call_method(Some(S_NAME), S_PATH, Some(S_NAME), method, body)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"));
}
