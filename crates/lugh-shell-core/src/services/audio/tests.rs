use super::model::{Class, ClassData, Defaults, Device};
use super::pactl::BoxFuture;
use super::*;
use crate::services::Event;
use tokio::sync::mpsc;

/// A sound server in memory.
#[derive(Debug, Default)]
struct Fake {
    volume: Mutex<f64>,
    writes: Mutex<Vec<Write>>,
    events: Mutex<Option<mpsc::Sender<Dirty>>>,
}

impl Audio for Fake {
    fn read(&self, class: Class) -> BoxFuture<'_, io::Result<ClassData>> {
        Box::pin(async move {
            Ok(match class {
                Class::Sinks => ClassData::Sinks(vec![Device {
                    id: "spk".into(),
                    name: "Speakers".into(),
                    icon: "speaker",
                    volume: *lock(&self.volume),
                    muted: false,
                }]),
                Class::Sources => ClassData::Sources(vec![]),
                Class::Streams => ClassData::Streams(vec![]),
                Class::Server => ClassData::Server(Defaults {
                    sink: "spk".into(),
                    source: String::new(),
                }),
            })
        })
    }
    fn write(&self, write: Write) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move {
            lock(&self.writes).push(write);
            Ok(())
        })
    }
    fn subscribe(&self) -> io::Result<mpsc::Receiver<Dirty>> {
        let (tx, rx) = mpsc::channel(8);
        *lock(&self.events) = Some(tx);
        Ok(rx)
    }
}

async fn next_patch(rx: &mut mpsc::UnboundedReceiver<Event>) -> Value {
    match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
        Ok(Some(Event::Patch { data, .. })) => Value::Object(data),
        other => panic!("expected a patch, got {other:?}"),
    }
}

#[tokio::test]
async fn follows_the_server_and_does_not_echo_its_own_writes() {
    let fake = Arc::new(Fake::default());
    *lock(&fake.volume) = 0.4;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let sink = Sink::new(move |e| {
        let _ = tx.send(e);
    });
    let backend: Arc<dyn Audio> = fake.clone();
    let svc = AudioService::spawn(backend, sink, &tokio::runtime::Handle::current());

    // First read: the whole visible state.
    let first = next_patch(&mut rx).await;
    assert_eq!(first["volume"], 0.4);
    assert_eq!(first["outputs"][0]["devId"], "spk");
    assert_eq!(svc.state()["outputs"][0]["active"], true);

    // Someone else changes the volume: one patch, one key.
    *lock(&fake.volume) = 0.6;
    let events = lock(&fake.events).clone();
    let Some(events) = events else {
        panic!("not subscribed")
    };
    assert!(events.send(Dirty::of(&[Class::Sinks])).await.is_ok());
    assert_eq!(
        next_patch(&mut rx).await,
        serde_json::json!({ "volume": 0.6 })
    );

    // The UI drags: the last value is written, nothing is echoed, and the
    // state already shows what the UI shows.
    for v in [0.61, 0.7, 0.8] {
        assert_eq!(svc.call("setVolume", &[v.into()]), Ok(Value::Null));
    }
    assert_eq!(svc.state()["volume"], 0.8);
    *lock(&fake.volume) = 0.8;
    assert!(events.send(Dirty::of(&[Class::Sinks])).await.is_ok());
    tokio::time::sleep(model::ECHO_HOLD + Duration::from_millis(150)).await;
    assert!(rx.try_recv().is_err(), "own change was echoed");
    let writes = lock(&fake.writes).clone();
    assert!(writes.len() <= 3, "writes were not coalesced: {writes:?}");
    assert_eq!(writes.last(), Some(&Write::Volume(0.8)));

    // Bad calls are refused without side effects.
    assert!(matches!(
        svc.call("setOutput", &["nope".into()]),
        Err(CallError::Failed(_))
    ));
    assert!(matches!(
        svc.call("setVolume", &[]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("explode", &[]),
        Err(CallError::UnknownMethod(_))
    ));

    // The server goes away: everything empties.
    drop(events);
    *lock(&fake.events) = None;
    let gone = next_patch(&mut rx).await;
    assert_eq!(gone["outputs"], serde_json::json!([]));
    assert_eq!(gone["volume"], 0.0);
}
