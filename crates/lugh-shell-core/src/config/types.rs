//! The section types of `desktop.toml` and their defaults.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Colour scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Light (the default).
    #[default]
    Light,
    /// Dark.
    Dark,
    /// Follows `appearance.auto_dark` (sun or fixed times).
    Auto,
}

/// Accent colour (DESIGN-SYSTEM accent variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// Amber (the default, Lugh's brand colour).
    #[default]
    Amber,
    /// Teal.
    Teal,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Red.
    Red,
    /// Graphite.
    Graphite,
}

impl Accent {
    /// The six presets, in display order.
    pub const ALL: [Self; 6] = [
        Self::Amber,
        Self::Teal,
        Self::Green,
        Self::Blue,
        Self::Red,
        Self::Graphite,
    ];

    /// The name used in `desktop.toml` and by the QML theme (`"amber"`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Teal => "teal",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Graphite => "graphite",
        }
    }

    /// The preset called `name`, if it is one of the six.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// Desktop mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Lugh mode: top bar and dock (the default).
    #[default]
    Lugh,
    /// Classic mode: taskbar and start menu.
    Classic,
    /// Focus mode: tiling, thin bar.
    Focus,
}

/// Side of the window buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowButtons {
    /// Per mode (the default).
    #[default]
    Auto,
    /// Left.
    Left,
    /// Right.
    Right,
}

/// Reduce-motion preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReduceMotion {
    /// Follow the system/toolkit setting (the default).
    #[default]
    System,
    /// Always reduce motion.
    On,
    /// Never reduce motion.
    Off,
}

/// `[appearance]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Appearance {
    /// Colour scheme (`light`).
    pub theme: Theme,
    /// Accent colour (`amber`).
    pub accent: Accent,
    /// `lugh://wallpapers/<name>`, or a file or folder path.
    pub wallpaper: String,
    /// Wallpaper for the dark theme, same forms; `""` (default) means the
    /// bundled dark art.
    pub wallpaper_dark: String,
    /// Freedesktop icon theme name (`Papirus`).
    pub icon_theme: String,
    /// Glass surfaces (`true`).
    pub transparency: bool,
    /// Reduce animations (`false`); `accessibility.reduce_motion` wins when
    /// set to `on` or `off`.
    pub reduce_motion: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            accent: Accent::default(),
            wallpaper: "lugh://wallpapers/dawn".into(),
            wallpaper_dark: String::new(),
            icon_theme: "Papirus".into(),
            transparency: true,
            reduce_motion: false,
        }
    }
}

/// `[desktop]`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Desktop {
    /// Desktop mode (`lugh`).
    pub mode: Mode,
    /// Window button side (`auto`).
    pub window_buttons: WindowButtons,
}

/// `[dock]` (Lugh mode).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dock {
    /// Hide until the pointer reaches the bottom edge (`false`).
    pub autohide: bool,
    /// Magnify icons under the pointer (`false`).
    pub magnify: bool,
    /// Icon size in px, within [`DOCK_ICON_SIZES`](super::DOCK_ICON_SIZES) (`56`).
    pub icon_size: u32,
    /// Pinned desktop-entry ids, in order.
    pub pinned: Vec<String>,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            autohide: false,
            magnify: false,
            icon_size: 56,
            // The apps of the Minimal profile (lugh-desktop-minimal), by
            // their Debian desktop-file ids. Lugh's own Files, Store and
            // Settings take their places when they ship.
            pinned: ["firefox", "pcmanfm-qt", "foot", "vlc"]
                .map(String::from)
                .to_vec(),
        }
    }
}

/// `[bar]` (top bar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bar {
    /// Show the date next to the clock (`true`).
    pub show_date: bool,
    /// 24-hour clock (`true`).
    pub clock_24h: bool,
    /// Show the battery percentage next to its icon (`false`).
    pub show_battery_percent: bool,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            show_date: true,
            clock_24h: true,
            show_battery_percent: false,
        }
    }
}

/// Per-app notification settings (`[notifications.per_app."<app id>"]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppNotifications {
    /// Show popups (`true`); when `false` notifications only go to history.
    pub banners: bool,
}

impl Default for AppNotifications {
    fn default() -> Self {
        Self { banners: true }
    }
}

/// `[notifications]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notifications {
    /// Do Not Disturb (`false`). Read from `do_not_disturb` or `dnd`.
    pub do_not_disturb: bool,
    /// Popup lifetime in ms, within [`POPUP_TIMEOUTS_MS`](super::POPUP_TIMEOUTS_MS) (`5000`).
    pub popup_timeout_ms: u32,
    /// Per-app overrides, by desktop-entry id.
    pub per_app: BTreeMap<String, AppNotifications>,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            popup_timeout_ms: 5000,
            per_app: BTreeMap::new(),
        }
    }
}

/// `[accessibility]`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Accessibility {
    /// Reduce motion (`system`).
    pub reduce_motion: ReduceMotion,
    /// Larger text (`false`).
    pub large_text: bool,
    /// High-contrast theme (`false`).
    pub high_contrast: bool,
}

/// `[bindings.*]`: key chord → action (`shell.*`, `wm.*`, `session.*`,
/// `exec …`), see docs/specs/shell.md §Configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bindings {
    /// Lugh-mode preset.
    pub lugh: BTreeMap<String, String>,
    /// Focus-mode preset.
    pub focus: BTreeMap<String, String>,
    /// User bindings, applied on top of the active preset.
    pub user: BTreeMap<String, String>,
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            lugh: map(&[
                ("Super+Space", "shell.launcher"),
                ("Super+Tab", "shell.overview"),
                ("Super+L", "session.lock"),
                ("Super+T", "wm.toggle-tiling"),
                ("Super+Q", "wm.close"),
                ("Print", "shell.screenshot area"),
            ]),
            focus: map(&[
                ("Super+Space", "shell.launcher"),
                ("Super+Return", "exec foot"),
                ("Super+H", "wm.focus left"),
                ("Super+L", "session.lock"),
                ("Super+Q", "wm.close"),
                ("Print", "shell.screenshot area"),
            ]),
            user: BTreeMap::new(),
        }
    }
}
