use super::model::Track;
use super::values::track;
use super::*;
use zvariant::{Array, Dict, ObjectPath, Signature, Value as V};

fn metadata(artist: V<'static>, length: V<'static>) -> V<'static> {
    let mut d = Dict::new(&Signature::Str, &Signature::Variant);
    let mut put = |k: &'static str, v: V<'static>| {
        assert!(d.append(V::from(k), V::Value(Box::new(v))).is_ok());
    };
    let id = ObjectPath::try_from("/org/mpris/MediaPlayer2/Track/7");
    put("mpris:trackid", id.map(V::from).unwrap_or(V::from("")));
    put("xesam:title", V::from("Umuhanzi w'Ijuru"));
    put("xesam:artist", artist);
    put("mpris:artUrl", V::from("file:///tmp/cover.png"));
    put("mpris:length", length);
    put("xesam:album", V::from("ignored"));
    V::Dict(d)
}

#[test]
fn metadata_becomes_a_track() {
    let artists = Array::from(vec!["Meddy", "The Ben"]);
    let t = track(&metadata(V::Array(artists), V::I64(200_000_000)));
    assert_eq!(
        t,
        Some(Track {
            id: "/org/mpris/MediaPlayer2/Track/7".into(),
            title: "Umuhanzi w'Ijuru".into(),
            artist: "Meddy, The Ben".into(),
            art_url: "file:///tmp/cover.png".into(),
            length_us: 200_000_000,
        })
    );
    // Players that bend the spec: one artist as a string, length as u64.
    let t = track(&metadata(V::from("Meddy"), V::U64(5))).unwrap_or_default();
    assert_eq!((t.artist.as_str(), t.length_us), ("Meddy", 5));
    assert_eq!(track(&V::from("not a dict")), None);
}

#[test]
fn property_maps_become_updates() {
    let mut props: HashMap<String, OwnedValue> = HashMap::new();
    let mut put = |k: &str, v: V<'static>| {
        if let Ok(v) = OwnedValue::try_from(v) {
            props.insert(k.to_owned(), v);
        }
    };
    put("PlaybackStatus", V::from("Paused"));
    put("Position", V::I64(42));
    put("Volume", V::F64(1.0));
    let update = player_update(&props);
    assert_eq!(update.playing, Some(false));
    assert_eq!(update.position_us, Some(42));
    assert_eq!(update.track, None);

    assert_eq!(status_playing(&V::from("Playing")), Some(true));
    assert_eq!(status_playing(&V::from("Stopped")), Some(false));
    assert_eq!(status_playing(&V::I64(1)), None);
    assert_eq!(player_update(&HashMap::new()), Update::default());
}

#[test]
fn calls_without_a_player_fail_quietly() {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() else {
        return;
    };
    let svc = MediaService {
        inner: Arc::new(Inner {
            sink: Sink::new(|_| {}),
            view: Mutex::default(),
            bus: Mutex::default(),
        }),
        runtime: rt.handle().clone(),
        task: rt.spawn(async {}),
    };
    assert_eq!(svc.state()["hasPlayer"], false);
    assert_eq!(svc.state()["position"], 0.0);
    assert!(matches!(
        svc.call("playPause", &[]),
        Err(CallError::Failed(_))
    ));
    assert!(matches!(
        svc.call("stop", &[]),
        Err(CallError::UnknownMethod(_))
    ));
}
