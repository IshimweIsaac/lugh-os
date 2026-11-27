use super::*;
use std::time::Duration;

const VLC: &str = "org.mpris.MediaPlayer2.vlc";
const FIREFOX: &str = "org.mpris.MediaPlayer2.firefox.instance_1_84";

fn track(id: &str, title: &str, length_us: i64) -> Track {
    Track {
        id: id.into(),
        title: title.into(),
        artist: "Meddy".into(),
        art_url: String::new(),
        length_us,
    }
}

fn playing(on: bool) -> Update {
    Update {
        playing: Some(on),
        ..Update::default()
    }
}

#[test]
fn player_names() {
    assert!(is_player_name(VLC));
    assert!(is_player_name(FIREFOX));
    assert!(!is_player_name("org.mpris.MediaPlayer2.playerctld"));
    assert!(!is_player_name("org.mpris.MediaPlayer2."));
    assert!(!is_player_name("org.freedesktop.Notifications"));
    assert_eq!(name_from_bus(FIREFOX), "Firefox");
    assert_eq!(name_from_bus(VLC), "Vlc");
}

#[test]
fn art_urls() {
    assert_eq!(art_url("file:///tmp/cover.png"), "file:///tmp/cover.png");
    assert_eq!(
        art_url(" https://i.scdn.co/image/ab67 "),
        "https://i.scdn.co/image/ab67"
    );
    assert_eq!(art_url("data:image/png;base64,AAAA"), "");
    assert_eq!(art_url("cover.png"), "");
    assert_eq!(art_url(""), "");
}

#[test]
fn no_player_is_an_empty_state() {
    let mut players = Players::default();
    assert_eq!(players.state(), MediaState::default());
    assert_eq!(players.active(), None);
    // A name that has not answered yet does not count.
    players.add(VLC, ":1.50");
    assert!(!players.state().has_player);
    assert_eq!(players.state().to_json()["hasPlayer"], false);
}

#[test]
fn the_latest_playing_player_wins_then_the_latest_changed() {
    let mut players = Players::default();
    players.add(VLC, ":1.50");
    players.add(FIREFOX, ":1.60");
    players.update(VLC, playing(true));
    assert_eq!(players.active(), Some(VLC));
    players.update(FIREFOX, playing(true));
    assert_eq!(players.active(), Some(FIREFOX));

    // Metadata churn in the older one does not steal the focus.
    players.update(
        VLC,
        Update {
            track: Some(track("/1", "Slowly", 1)),
            ..Update::default()
        },
    );
    assert_eq!(players.active(), Some(FIREFOX));

    // Firefox pauses: VLC is the only one playing.
    players.update(FIREFOX, playing(false));
    assert_eq!(players.active(), Some(VLC));

    // Both paused: the one paused last stays on screen.
    players.update(VLC, playing(false));
    assert_eq!(players.active(), Some(VLC));
    players.update(FIREFOX, playing(true));
    players.update(FIREFOX, playing(false));
    assert_eq!(players.active(), Some(FIREFOX));

    players.remove(FIREFOX);
    assert_eq!(players.active(), Some(VLC));
    assert_eq!(players.bus_of(":1.50"), Some(VLC));
    assert_eq!(players.bus_of(":1.60"), None);
    players.clear();
    assert!(!players.state().has_player);
}

#[test]
fn position_is_asked_for_on_track_and_play_changes_only() {
    let mut players = Players::default();
    players.add(VLC, ":1.50");
    // First answer carries its own position: nothing more to ask.
    let loaded = Update {
        identity: Some("VLC media player".into()),
        playing: Some(true),
        track: Some(track("/1", "Umuhanzi w'Ijuru", 200_000_000)),
        position_us: Some(68_000_000),
    };
    assert!(!players.update(VLC, loaded));
    let s = players.state();
    assert_eq!(
        (s.player.as_str(), s.title.as_str(), s.playing),
        ("VLC media player", "Umuhanzi w'Ijuru", true)
    );
    assert!((s.position - 0.34).abs() < 1e-9);

    // Same track again (art arrived late): no question, no reset.
    let mut same = track("/1", "Umuhanzi w'Ijuru", 200_000_000);
    same.art_url = "file:///tmp/a.png".into();
    assert!(!players.update(
        VLC,
        Update {
            track: Some(same),
            ..Update::default()
        }
    ));
    assert!((players.state().position - 0.34).abs() < 1e-9);
    assert_eq!(players.state().art_url, "file:///tmp/a.png");

    // Pause, same status repeated, next track.
    assert!(players.update(VLC, playing(false)));
    assert!(!players.update(VLC, playing(false)));
    assert!(players.update(
        VLC,
        Update {
            track: Some(track("/2", "Slowly", 180_000_000)),
            ..Update::default()
        }
    ));
    assert!(players.state().position.abs() < 1e-9); // new track starts at 0

    // Seeked / answer to the question.
    assert!(!players.update(
        VLC,
        Update {
            position_us: Some(90_000_000),
            ..Update::default()
        }
    ));
    assert!((players.state().position - 0.5).abs() < 1e-9);

    // Unknown length or a position past the end stay inside 0..1.
    players.update(
        VLC,
        Update {
            position_us: Some(999_000_000),
            ..Update::default()
        },
    );
    assert!((players.state().position - 1.0).abs() < 1e-9);
    players.update(
        VLC,
        Update {
            track: Some(track("/3", "Stream", 0)),
            position_us: Some(5),
            ..Update::default()
        },
    );
    assert!(players.state().position.abs() < 1e-9);
    // An unknown player is ignored.
    assert!(!players.update("org.mpris.MediaPlayer2.nope", playing(true)));
}

#[test]
fn patches_carry_only_changed_keys() {
    let mut view = View::default();
    let now = Instant::now();
    assert!(view.reconcile(now).is_empty());

    view.players.add(VLC, ":1.50");
    view.players.update(
        VLC,
        Update {
            identity: Some("VLC".into()),
            playing: Some(true),
            track: Some(track("/1", "Slowly", 100)),
            position_us: Some(25),
        },
    );
    let first = Value::Object(view.reconcile(now));
    assert_eq!(
        first,
        json!({
            "hasPlayer": true, "player": "VLC", "title": "Slowly",
            "artist": "Meddy", "playing": true, "position": 0.25,
        })
    );
    assert!(view.reconcile(now).is_empty());

    view.players.update(VLC, playing(false));
    assert_eq!(
        Value::Object(view.reconcile(now)),
        json!({ "playing": false })
    );

    view.players.remove(VLC);
    let gone = view.reconcile(now);
    assert_eq!(gone["hasPlayer"], false);
    assert_eq!(gone["title"], "");
    assert!(!gone.contains_key("playing")); // already false
    assert_eq!(view.shown, MediaState::default());
}

#[test]
fn a_toggle_by_the_ui_is_held_then_corrected() {
    let t0 = Instant::now();
    let ms = Duration::from_millis;
    let mut view = View::default();
    view.players.add(VLC, ":1.50");
    view.players.update(VLC, playing(true));
    view.reconcile(t0);

    // The UI pauses; the player has not reacted when its art changes.
    view.ui_toggled_playing(t0 + ms(250));
    assert!(!view.shown.playing);
    assert!(view.reconcile(t0 + ms(40)).is_empty());

    // The player follows: nothing to patch.
    view.players.update(VLC, playing(false));
    assert!(view.reconcile(t0 + ms(80)).is_empty());

    // A player that ignores the toggle is corrected after the hold.
    view.ui_toggled_playing(t0 + ms(350));
    assert!(view.shown.playing);
    assert!(view.reconcile(t0 + ms(200)).is_empty());
    assert_eq!(
        Value::Object(view.reconcile(t0 + ms(350))),
        json!({ "playing": false })
    );
}
