use super::render::render_document;
use super::*;

fn parse(text: &str) -> (DesktopConfig, Vec<ConfigWarning>) {
    DesktopConfig::from_toml_str(text)
}

#[test]
fn empty_file_is_defaults() {
    let (c, w) = parse("");
    assert!(w.is_empty());
    assert_eq!(c, DesktopConfig::default());
    assert_eq!(c.dock.icon_size, 56);
    assert_eq!(c.dock.pinned[2], "foot");
    assert_eq!(c.notifications.popup_timeout_ms, 5000);
    assert_eq!(c.appearance.accent, Accent::Amber);
}

#[test]
fn settings_md_excerpt_reads_cleanly() {
    let text = r#"
schema = 1

[appearance]
theme = "dark"
auto_dark = { mode = "sun", start = "19:00", end = "07:00" }
accent = "teal"
wallpaper = "/home/amara/Pictures/lake.jpg"
transparency = false
cursor_size = 24

[desktop]
mode = "focus"
window_buttons = "left"
hot_corners = { top_left = "overview" }

[dock]
autohide = true
icon_size = 64
pinned = ["firefox", "vlc"]

[taskbar]
position = "bottom"

[notifications]
do_not_disturb = true
per_app = { "org.telegram.desktop" = { banners = false } }

[accessibility]
reduce_motion = "on"
high_contrast = true
text_scale = 1.0

[bindings.user]
"Super+E" = "exec lugh-files"
"#;
    let (c, w) = parse(text);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(c.appearance.theme, Theme::Dark);
    assert_eq!(c.appearance.accent, Accent::Teal);
    assert!(!c.appearance.transparency);
    assert_eq!(c.desktop.mode, Mode::Focus);
    assert_eq!(c.desktop.window_buttons, WindowButtons::Left);
    assert!(c.dock.autohide);
    assert_eq!(c.dock.icon_size, 64);
    assert_eq!(c.dock.pinned, ["firefox", "vlc"]);
    assert!(c.notifications.do_not_disturb);
    assert!(!c.notifications.per_app["org.telegram.desktop"].banners);
    assert_eq!(c.accessibility.reduce_motion, ReduceMotion::On);
    assert!(c.reduce_motion(false));
    assert_eq!(c.bindings.lugh, Bindings::default().lugh, "preset kept");
    let eff = c.bindings_for(Mode::Focus);
    assert_eq!(eff["Super+E"], "exec lugh-files");
    assert_eq!(eff["Super+Return"], "exec foot");
}

#[test]
fn invalid_values_fall_back_per_key() {
    let text = r#"
schema = "one"
[appearance]
theme = "purple"
accent = 7
wallpaper = "lugh://wallpapers/dusk"
[desktop]
mode = "tablet"
[dock]
icon_size = 300
magnify = "yes"
pinned = ["firefox", 3, "vlc"]
[bar]
clock_24h = false
[notifications]
dnd = true
popup_timeout_ms = -5
per_app = { "a" = 1, "b" = { banners = "no" } }
[accessibility]
reduce_motion = false
large_text = 1
[bindings]
lugh = "nope"
user = { "Super+E" = "exec lugh-files", "Super+X" = 5 }
"#;
    let (c, w) = parse(text);
    let keys: Vec<&str> = w.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "schema",
            "appearance.theme",
            "appearance.accent",
            "desktop.mode",
            "dock.magnify",
            "dock.icon_size",
            "dock.pinned",
            "notifications.popup_timeout_ms",
            "notifications.per_app.a",
            "notifications.per_app.b.banners",
            "accessibility.large_text",
            "bindings.lugh",
            "bindings.user.\"Super+X\"",
        ]
    );
    assert!(w[1].message.contains("\"purple\"") && w[1].message.contains("\"light\""));
    assert_eq!(c.schema, 1);
    assert_eq!(c.appearance.theme, Theme::Light);
    assert_eq!(c.appearance.accent, Accent::Amber);
    assert_eq!(c.appearance.wallpaper, "lugh://wallpapers/dusk");
    assert_eq!(c.desktop.mode, Mode::Lugh);
    assert_eq!(c.dock.icon_size, 80, "clamped");
    assert!(!c.dock.magnify);
    assert_eq!(c.dock.pinned, ["firefox", "vlc"]);
    assert!(!c.bar.clock_24h);
    assert!(c.notifications.do_not_disturb, "dnd alias");
    assert_eq!(c.notifications.popup_timeout_ms, 1000);
    assert!(c.notifications.per_app["b"].banners);
    assert!(!c.notifications.per_app.contains_key("a"));
    assert_eq!(c.accessibility.reduce_motion, ReduceMotion::Off);
    assert!(!c.reduce_motion(true));
    assert_eq!(c.bindings.lugh, Bindings::default().lugh);
    assert_eq!(c.bindings.user.len(), 1);
}

#[test]
fn wrong_section_types_and_garbage() {
    let (c, w) = parse("dock = 3\nbar = [1]\n");
    assert_eq!(w.len(), 2);
    assert_eq!(c.dock, Dock::default());
    let (c, w) = parse("this is [not toml");
    assert_eq!(w.len(), 1);
    assert!(w[0].key.is_empty() && w[0].to_string().contains("not valid TOML"));
    assert_eq!(c, DesktopConfig::default());
    let (c, w) = parse("schema = 2\n[dock]\nicon_size = 48\n");
    assert_eq!(w.len(), 1);
    assert_eq!((c.schema, c.dock.icon_size), (2, 48));
}

#[test]
fn round_trip_keeps_unknown_keys() {
    let text = r#"
schema = 1
future_key = [1.5, 2, "x"]
[appearance]
theme = "auto"
auto_dark = { mode = "fixed", start = "19:00", end = "07:00" }
[input]
keyboard_layouts = ["us", "fr"]
touchpad = { tap_to_click = true }
[notifications]
dnd = true
per_app = { "org.telegram.desktop" = { banners = false, sound = "quiet" }, "old.app" = { banners = false } }
[bindings.user]
"Super+E" = "exec lugh-files"
"Super+Old" = "exec old"
"#;
    let (mut c, w) = parse(text);
    assert!(w.is_empty(), "{w:?}");
    c.dock.icon_size = 48;
    c.bindings.user.remove("Super+Old");
    c.notifications.per_app.remove("old.app");
    let out = c.to_toml_string().unwrap();
    let doc: Table = out.parse().expect("output is valid TOML");
    assert_eq!(
        doc["future_key"],
        Value::Array(vec![
            Value::Float(1.5),
            Value::Integer(2),
            Value::String("x".into())
        ])
    );
    assert_eq!(doc["input"]["keyboard_layouts"][1].as_str(), Some("fr"));
    assert_eq!(
        doc["appearance"]["auto_dark"]["mode"].as_str(),
        Some("fixed")
    );
    assert_eq!(doc["appearance"]["theme"].as_str(), Some("auto"));
    assert_eq!(doc["dock"]["icon_size"].as_integer(), Some(48));
    assert_eq!(doc["notifications"]["do_not_disturb"].as_bool(), Some(true));
    assert!(doc["notifications"].get("dnd").is_none());
    let tg = &doc["notifications"]["per_app"]["org.telegram.desktop"];
    assert_eq!(
        tg["sound"].as_str(),
        Some("quiet"),
        "unknown nested key kept"
    );
    assert!(doc["notifications"]["per_app"].get("old.app").is_none());
    assert!(doc["bindings"]["user"].get("Super+Old").is_none());
    assert_eq!(
        doc["bindings"]["lugh"]["Super+Space"].as_str(),
        Some("shell.launcher")
    );

    let (again, w) = parse(&out);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(again.dock, c.dock);
    assert_eq!(again.bindings, c.bindings);
    assert_eq!(again.to_toml_string().unwrap(), out, "stable output");
}

#[test]
fn emitter_escapes() {
    let mut t = Table::new();
    t.insert(
        "plain".into(),
        Value::String("a \"q\" \\ \n\t\u{1}é".into()),
    );
    t.insert("odd key.x".into(), Value::Float(3.0));
    t.insert("big".into(), Value::Float(1e300));
    t.insert("arr".into(), Value::Array(vec![Value::Table(Table::new())]));
    let out = render_document(&t);
    let back: Table = out.parse().unwrap();
    assert_eq!(back, t);
}

#[test]
fn save_atomic_and_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lugh").join(FILE_NAME);

    // Missing file: defaults; save creates the directory.
    let c = DesktopConfig::load(&path).unwrap();
    assert_eq!(c, DesktopConfig::default());
    c.save_atomic(&path).unwrap();
    assert_eq!(
        DesktopConfig::load(&path).unwrap(),
        DesktopConfig::load(&path).unwrap()
    );
    assert!(!sibling(&path, ".bak").exists());

    // A corrupt file is backed up before being replaced.
    std::fs::write(&path, "theme = \n[[[").unwrap();
    let mut c = DesktopConfig::load(&path).unwrap();
    c.appearance.theme = Theme::Dark;
    c.save_atomic(&path).unwrap();
    assert_eq!(
        std::fs::read_to_string(sibling(&path, ".bak")).unwrap(),
        "theme = \n[[["
    );
    assert_eq!(
        DesktopConfig::load(&path).unwrap().appearance.theme,
        Theme::Dark
    );

    // No temporary files are left behind.
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn appearance_additions_default_and_round_trip() {
    let (c, w) = parse("[appearance]\ntheme = \"dark\"\n");
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(c.appearance.icon_theme, "Papirus");
    assert_eq!(c.appearance.wallpaper_dark, "");
    let (c, _) = parse("[appearance]\nicon_theme = \"Adwaita\"\nwallpaper_dark = \"/a b.jpg\"\n");
    let text = c.to_toml_string().unwrap_or_default();
    let (again, w) = parse(&text);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(again.appearance.icon_theme, "Adwaita");
    assert_eq!(again.appearance.wallpaper_dark, "/a b.jpg");
    for a in Accent::ALL {
        assert_eq!(Accent::from_name(a.name()), Some(a));
    }
    assert_eq!(Accent::from_name("purple"), None);
}

#[test]
fn unreadable_path_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    // A directory where the file should be.
    let path = dir.path().join(FILE_NAME);
    std::fs::create_dir(&path).unwrap();
    assert!(matches!(
        DesktopConfig::load(&path),
        Err(DesktopConfigError::Read { .. })
    ));
    assert!(DesktopConfig::default().save_atomic(&path).is_err());
}
