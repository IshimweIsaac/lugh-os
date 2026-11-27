use std::sync::{RwLock, mpsc};
use std::time::Duration;

use super::*;
use crate::services::{Event, Sink};

#[test]
fn wallpaper_sources() {
    let home = Path::new("/home/amara");
    assert_eq!(wallpaper_source("lugh://wallpapers/dawn", Some(home)), "");
    assert_eq!(wallpaper_source("", Some(home)), "");
    assert_eq!(
        wallpaper_source("/usr/share/a b.jpg", Some(home)),
        "file:///usr/share/a%20b.jpg"
    );
    assert_eq!(
        wallpaper_source("~/Pictures/x.png", Some(home)),
        "file:///home/amara/Pictures/x.png"
    );
    assert_eq!(
        wallpaper_source("file:///x.png", Some(home)),
        "file:///x.png"
    );
    assert_eq!(wallpaper_source("relative.png", None), "");
}

#[test]
fn wallpaper_settings_round_trip() {
    assert_eq!(
        wallpaper_setting("", "lugh://wallpapers/dawn"),
        "lugh://wallpapers/dawn"
    );
    assert_eq!(wallpaper_setting("/a/b.png", "d"), "/a/b.png");
    assert_eq!(
        wallpaper_setting("file:///usr/share/a%20b%C3%A9.jpg", "d"),
        "/usr/share/a bé.jpg"
    );
    assert_eq!(wallpaper_setting("file:///100%.png", "d"), "/100%.png");
    assert_eq!(
        wallpaper_source(&wallpaper_setting("file:///a%20b.jpg", "d"), None),
        "file:///a%20b.jpg"
    );
}

#[test]
fn view_follows_the_config() {
    let (c, _) = DesktopConfig::from_toml_str(
        "[appearance]\ntheme = \"dark\"\naccent = \"teal\"\ntransparency = false\n\
         wallpaper = \"/w/light.jpg\"\nwallpaper_dark = \"/w/dark.jpg\"\nicon_theme = \"Adwaita\"\n\
         [accessibility]\nreduce_motion = \"on\"\n",
    );
    let v = view_of(&c, None);
    assert_eq!(
        Value::Object(v.json()),
        json!({
            "dark": true,
            "accent": "teal",
            "reduceMotion": true,
            "transparency": false,
            "wallpaperLight": "file:///w/light.jpg",
            "wallpaperDark": "file:///w/dark.jpg",
            "iconTheme": "Adwaita",
        })
    );
    // `auto` is light for now; defaults.
    let (c, _) = DesktopConfig::from_toml_str("[appearance]\ntheme = \"auto\"\n");
    let d = view_of(&c, None);
    assert!(!d.dark);
    assert_eq!(d.icon_theme, "Papirus");
    assert_eq!(d.wallpaper_light, "");
    // Diff carries only what changed.
    let mut e = d.clone();
    e.accent = "red";
    assert_eq!(
        Value::Object(diff(&d.json(), &e.json())),
        json!({ "accent": "red" })
    );
    assert!(diff(&d.json(), &d.json()).is_empty());
}

#[test]
fn mirror_commands_cover_both_themes() {
    assert_eq!(mirror_commands(true)[0][3], "prefer-dark");
    assert_eq!(mirror_commands(false)[0][3], "default");
    assert_eq!(mirror_commands(true)[1][3], "Adwaita-dark");
}

#[test]
fn titlebar_buttons_are_read_from_the_shell_section() {
    let conf =
        "[general]\ntitlebarButtons=close\n\n[shell]\nfoo=1\ntitlebarButtons=\"close,minimize\"\n";
    assert_eq!(titlebar_buttons(conf).as_deref(), Some("close,minimize"));
    assert_eq!(
        titlebar_buttons("[shell]\ntitlebarButtons=close\n").as_deref(),
        Some("close")
    );
    assert_eq!(titlebar_buttons("[general]\ntitlebarButtons=close\n"), None);
    assert_eq!(titlebar_buttons(""), None);
}

#[test]
fn button_layout_keeps_known_buttons_on_the_right() {
    assert_eq!(button_layout(None), "appmenu:minimize,maximize,close");
    assert_eq!(button_layout(Some("close")), "appmenu:close");
    assert_eq!(
        button_layout(Some(" maximize , close,close ")),
        "appmenu:maximize,close"
    );
    assert_eq!(
        button_layout(Some("menu:spacer")),
        "appmenu:minimize,maximize,close"
    );
    assert_eq!(button_layout(Some("")), "appmenu:minimize,maximize,close");
}

/// A service over a config file in a temp dir. Calls that save go to the
/// default path, so only `reload` and the pure parts are exercised with
/// files here; `change` is tested through a context whose save target is
/// redirected by `XDG_CONFIG_HOME` in the live check (svc_dump).
fn rig(
    text: &str,
) -> (
    AppearanceService,
    mpsc::Receiver<Event>,
    tempfile::TempDir,
    tokio::runtime::Runtime,
) {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("tempdir: {e}"));
    let path = dir.path().join("desktop.toml");
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("write: {e}"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap_or_else(|e| panic!("runtime: {e}"));
    let (tx, rx) = mpsc::channel();
    let config = DesktopConfig::load(&path).unwrap_or_default();
    let ctx = Context {
        sink: Sink::new(move |e| {
            let _ = tx.send(e);
        }),
        runtime: rt.handle().clone(),
        config: Arc::new(RwLock::new(config)),
    };
    let mut svc = AppearanceService::new(ctx, Some(path));
    svc.gsettings = None; // never touch the host desktop from tests
    svc.hyprctl = None;
    (svc, rx, dir, rt)
}

#[test]
fn state_matches_the_contract() {
    let (svc, _rx, _dir, _rt) = rig("[appearance]\naccent = \"green\"\n");
    assert_eq!(
        svc.state(),
        json!({
            "dark": false,
            "accent": "green",
            "reduceMotion": false,
            "transparency": true,
            "wallpaperLight": "",
            "wallpaperDark": "",
            "wallpaperDir": "",
            "iconTheme": "Papirus",
        })
    );
}

#[test]
fn reload_reads_only_a_changed_file_and_patches_the_difference() {
    let (svc, rx, dir, _rt) = rig("[appearance]\naccent = \"green\"\n");
    assert_eq!(svc.call("reload", &[]), Ok(Value::Bool(false)));
    assert!(rx.try_recv().is_err());

    let path = dir.path().join("desktop.toml");
    std::fs::write(&path, "[appearance]\naccent = \"blue\"\ntheme = \"dark\"\n")
        .unwrap_or_else(|e| panic!("write: {e}"));
    // Make sure the mtime differs even on coarse filesystems.
    let later = SystemTime::now() + Duration::from_secs(5);
    let f = std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap_or_else(|e| panic!("open: {e}"));
    f.set_modified(later)
        .unwrap_or_else(|e| panic!("mtime: {e}"));
    drop(f);

    assert_eq!(svc.call("reload", &[]), Ok(Value::Bool(true)));
    match rx.try_recv() {
        Ok(Event::Patch { service, data }) => {
            assert_eq!(service, "appearance");
            assert_eq!(
                Value::Object(data),
                json!({ "accent": "blue", "dark": true })
            );
        }
        other => panic!("expected a patch, got {other:?}"),
    }
    // The shared config other services read was replaced too.
    assert_eq!(svc.ctx.config().appearance.accent, Accent::Blue);
    assert_eq!(svc.call("reload", &[]), Ok(Value::Bool(false)));
    assert!(rx.try_recv().is_err());
}

#[test]
fn bad_calls_are_refused_without_side_effects() {
    let (svc, rx, _dir, _rt) = rig("");
    assert!(matches!(
        svc.call("setAccent", &[json!("purple")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("setDark", &[json!("yes")]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("setDark", &[]),
        Err(CallError::BadArgs(_))
    ));
    assert!(matches!(
        svc.call("explode", &[]),
        Err(CallError::UnknownMethod(_))
    ));
    assert!(rx.try_recv().is_err());
    assert_eq!(svc.ctx.config().appearance.accent, Accent::Amber);
}
