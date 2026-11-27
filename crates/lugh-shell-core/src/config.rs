//! `~/.config/lugh/desktop.toml`, schema v0 (`schema = 1`).
//!
//! The file is owned by `lugh-settingsd`; the shell and the first-run app
//! read it, and write it only through [`DesktopConfig::save_atomic`].
//!
//! ```toml
//! schema = 1
//!
//! [appearance]
//! theme = "light"                       # light | dark | auto
//! accent = "amber"                      # amber | teal | green | blue | red | graphite
//! wallpaper = "lugh://wallpapers/dawn"  # or a file/folder path
//! wallpaper_dark = ""                   # dark-theme wallpaper; "" = same rule as `wallpaper`
//! icon_theme = "Papirus"                # freedesktop icon theme name
//! transparency = true
//! reduce_motion = false                 # also see accessibility.reduce_motion
//!
//! [desktop]
//! mode = "lugh"                         # lugh | classic | focus
//! window_buttons = "auto"               # auto (per mode) | left | right
//!
//! [dock]                                # Lugh mode
//! autohide = false
//! magnify = false
//! icon_size = 56                        # 40..=80 px
//! pinned = ["firefox", "pcmanfm-qt", "foot", "vlc"]
//!
//! [bar]
//! show_date = true
//! clock_24h = true
//! show_battery_percent = false
//!
//! [notifications]
//! do_not_disturb = false                # `dnd` is read as an alias
//! popup_timeout_ms = 5000               # 1000..=120000
//! per_app = { "org.telegram.desktop" = { banners = false } }
//!
//! [accessibility]
//! reduce_motion = "system"              # system | on | off (true/false accepted)
//! large_text = false
//! high_contrast = false
//!
//! [bindings.lugh]                       # preset for Lugh (and, for now, Classic) mode
//! "Super+Space" = "shell.launcher"
//! [bindings.focus]                      # preset for Focus mode
//! "Super+Return" = "exec foot"
//! [bindings.user]                       # applied on top of the active preset
//! "Super+E" = "exec lugh-files"
//! ```
//!
//! Reading never fails because of the content: a key with an invalid value
//! falls back to its default (numbers out of range are clamped) and a
//! [`ConfigWarning`] is logged; a file that is not TOML at all yields the
//! defaults. Unknown keys and sections (e.g. `[taskbar]`, `[input]` from
//! settings.md) are kept and written back unchanged, so newer files survive
//! older software.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::Serialize;
use toml::{Table, Value};

mod read;
mod render;
#[cfg(test)]
mod tests;
mod types;

pub use types::{
    Accent, Accessibility, AppNotifications, Appearance, Bar, Bindings, Desktop, Dock, Mode,
    Notifications, ReduceMotion, Theme, WindowButtons,
};

/// Schema version this code reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// File name inside the Lugh config directory.
pub const FILE_NAME: &str = "desktop.toml";

/// Allowed dock icon sizes in pixels.
pub const DOCK_ICON_SIZES: std::ops::RangeInclusive<u32> = 40..=80;

/// Allowed notification popup timeouts in milliseconds.
pub const POPUP_TIMEOUTS_MS: std::ops::RangeInclusive<u32> = 1000..=120_000;

/// Errors from locating, reading or writing the file. Bad content is never
/// an error.
#[derive(Debug, thiserror::Error)]
pub enum DesktopConfigError {
    /// The config directory cannot be determined.
    #[error(transparent)]
    Location(#[from] lugh_common::ConfigError),

    /// The file exists but cannot be read.
    #[error("cannot read {}: {source}", path.display())]
    Read {
        /// File.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: io::Error,
    },

    /// The file cannot be written.
    #[error("cannot write {}: {source}", path.display())]
    Write {
        /// File.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: io::Error,
    },

    /// The settings cannot be represented as TOML (should not happen).
    #[error("cannot serialise settings: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// A problem found while reading; the affected key uses its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigWarning {
    /// Dotted key (`dock.icon_size`); empty for the whole file.
    pub key: String,
    /// What was wrong and what was used instead.
    pub message: String,
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.key.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{}: {}", self.key, self.message)
        }
    }
}

/// The whole of `desktop.toml`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DesktopConfig {
    /// Schema version ([`SCHEMA_VERSION`]).
    pub schema: u32,
    /// `[appearance]`.
    pub appearance: Appearance,
    /// `[desktop]`.
    pub desktop: Desktop,
    /// `[dock]`.
    pub dock: Dock,
    /// `[bar]`.
    pub bar: Bar,
    /// `[notifications]`.
    pub notifications: Notifications,
    /// `[accessibility]`.
    pub accessibility: Accessibility,
    /// `[bindings]`.
    pub bindings: Bindings,
    /// The document as read, keeping keys this version does not know.
    #[serde(skip)]
    raw: Table,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            appearance: Appearance::default(),
            desktop: Desktop::default(),
            dock: Dock::default(),
            bar: Bar::default(),
            notifications: Notifications::default(),
            accessibility: Accessibility::default(),
            bindings: Bindings::default(),
            raw: Table::new(),
        }
    }
}

impl DesktopConfig {
    /// `<config dir>/desktop.toml` (`~/.config/lugh/desktop.toml`).
    pub fn default_path() -> Result<PathBuf, DesktopConfigError> {
        Ok(lugh_common::config_dir()?.join(FILE_NAME))
    }

    /// Reads the file at the default location; see [`load`](Self::load).
    pub fn load_default_location() -> Result<Self, DesktopConfigError> {
        Self::load(Self::default_path()?)
    }

    /// Reads a file. A missing file gives the defaults; content problems are
    /// logged as warnings and never fail. Only I/O errors are returned.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DesktopConfigError> {
        let path = path.as_ref();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(DesktopConfigError::Read {
                    path: path.to_owned(),
                    source,
                });
            }
        };
        let (config, warnings) = Self::from_toml_str(&text);
        for w in &warnings {
            tracing::warn!(file = %path.display(), "{w}");
        }
        Ok(config)
    }

    /// Parses a document, returning the settings and what was wrong with it.
    pub fn from_toml_str(text: &str) -> (Self, Vec<ConfigWarning>) {
        let mut warnings = Vec::new();
        let raw: Table = match text.parse() {
            Ok(t) => t,
            Err(e) => {
                warnings.push(ConfigWarning {
                    key: String::new(),
                    message: format!("not valid TOML, using defaults: {e}"),
                });
                return (Self::default(), warnings);
            }
        };
        let config = Self::from_table(raw, &mut warnings);
        (config, warnings)
    }

    /// Whether to reduce motion, given the system/toolkit preference.
    pub fn reduce_motion(&self, system: bool) -> bool {
        match self.accessibility.reduce_motion {
            ReduceMotion::On => true,
            ReduceMotion::Off => false,
            ReduceMotion::System => system || self.appearance.reduce_motion,
        }
    }

    /// The bindings in effect for `mode`: its preset (Classic uses the Lugh
    /// preset until it has its own) with the user bindings on top.
    pub fn bindings_for(&self, mode: Mode) -> BTreeMap<String, String> {
        let preset = match mode {
            Mode::Lugh | Mode::Classic => &self.bindings.lugh,
            Mode::Focus => &self.bindings.focus,
        };
        let mut out = preset.clone();
        out.extend(self.bindings.user.clone());
        out
    }

    /// The document to write: the original with the known keys replaced, so
    /// unknown keys survive.
    pub fn to_toml_string(&self) -> Result<String, DesktopConfigError> {
        let mut doc = self.raw.clone();
        // A struct always serialises to a table.
        let known = match Value::try_from(self)? {
            Value::Table(t) => t,
            _ => Table::new(),
        };
        render::merge(&mut doc, known, &[]);
        if let Some(Value::Table(n)) = doc.get_mut("notifications") {
            n.remove("dnd");
        }
        Ok(render::render_document(&doc))
    }

    /// Writes the file atomically: a temporary file in the same directory,
    /// flushed, then renamed over the target. If the existing file is not
    /// valid TOML it is first copied to `<name>.bak`, so a hand-edited file
    /// with a typo is never lost. Creates the directory if needed.
    pub fn save_atomic(&self, path: impl AsRef<Path>) -> Result<(), DesktopConfigError> {
        let path = path.as_ref();
        let werr = |source| DesktopConfigError::Write {
            path: path.to_owned(),
            source,
        };
        let text = self.to_toml_string()?;
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(werr)?;
        }
        if let Ok(old) = std::fs::read_to_string(path)
            && old.parse::<Table>().is_err()
        {
            let bak = sibling(path, ".bak");
            std::fs::copy(path, &bak).map_err(werr)?;
            tracing::warn!(backup = %bak.display(), "replacing an unreadable settings file; kept a backup");
        }
        let tmp = sibling(path, &format!(".tmp-{}", std::process::id()));
        let written = (|| {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            std::fs::rename(&tmp, path)
        })();
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(werr(e));
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty())
            && let Ok(d) = std::fs::File::open(dir)
        {
            let _ = d.sync_all();
        }
        Ok(())
    }
}

/// `path` with `suffix` appended to its file name.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}
