//! `Services.appearance`: theme, accent, motion, glass, wallpapers, icons.
//!
//! State: `dark`, `accent`, `reduceMotion`, `transparency`, `wallpaperLight`,
//! `wallpaperDark`, `wallpaperDir`, `iconTheme`.
//! Methods: `setDark(on)`, `setAccent(name)`, `setReduceMotion(on)`,
//! `setTransparency(on)`, `setWallpaper(light, dark)`, `reload()`.
//!
//! The values live in `desktop.toml` (`[appearance]`); this service is the
//! one that writes them, through [`Context::update_config`]. There is no
//! file watcher: whoever edits the file from outside (Settings, the `lugh`
//! CLI) calls `appearance.reload`, which re-reads it when its mtime changed.
//!
//! - `theme = "auto"` is shown as light for now (no day/night schedule yet).
//! - `wallpaper = "lugh://wallpapers/<name>"` is the bundled art, which the
//!   UI finds itself: the state carries `""` for it, and a `file://` URL for
//!   a path.
//! - Inside a Lugh session the theme is mirrored to GTK apps with
//!   `gsettings` (colour scheme and a GTK theme hint), in the background and
//!   best-effort. Outside one (a developer running the shell core on another
//!   desktop) the host desktop's settings are left alone.
//! - The window title-bar buttons are mirrored the same way, to
//!   `org.gnome.desktop.wm.preferences button-layout` (GTK 3/4, libadwaita,
//!   Firefox and Qt's Adwaita decoration read it): always on the right, in
//!   the order of `[shell] titlebarButtons` in `lugh-shell.conf` (written by
//!   the shell's settings), `minimize,maximize,close` by default. It is
//!   applied at start, on theme changes and on every `reload()`.
//! - Hyprland's own title bars (lugh-hyprbars, styled by
//!   `/usr/share/lugh/hypr/lugh/titlebars.lua` from `desktop.toml` and
//!   `[shell] titlebarButtons`) are re-styled with
//!   `hyprctl reload config-only` when the theme or the buttons change.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde_json::{Map, Value, json};

use super::power::bus::diff;
use super::{CallError, Context, Service, args};
use crate::config::{Accent, DesktopConfig, ReduceMotion, Theme};

mod host;

use host::{
    button_layout, find_in_path, in_lugh_session, mirror_commands, run_quiet, shell_conf_path,
    titlebar_buttons, wallpaper_setting, wallpaper_source,
};

const NAME: &str = "appearance";

/// Starts the service (see `services` module docs for the rules).
#[must_use]
pub fn start(ctx: &Context) -> Box<dyn Service> {
    let service = AppearanceService::new(ctx.clone(), DesktopConfig::default_path().ok());
    let dark = service.view().dark;
    // The compositor read both files itself when it loaded its config.
    service.remember_title_bars(dark);
    service.mirror_theme(dark);
    Box::new(service)
}

/// The QML-visible state, derived from the config.
#[derive(Debug, Clone, PartialEq, Eq)]
struct View {
    dark: bool,
    accent: &'static str,
    reduce_motion: bool,
    transparency: bool,
    wallpaper_light: String,
    wallpaper_dark: String,
    icon_theme: String,
}

fn view_of(config: &DesktopConfig, home: Option<&Path>) -> View {
    let a = &config.appearance;
    View {
        // `auto` follows nothing yet: light.
        dark: a.theme == Theme::Dark,
        accent: a.accent.name(),
        reduce_motion: config.reduce_motion(false),
        transparency: a.transparency,
        wallpaper_light: wallpaper_source(&a.wallpaper, home),
        wallpaper_dark: wallpaper_source(&a.wallpaper_dark, home),
        icon_theme: a.icon_theme.clone(),
    }
}

impl View {
    fn json(&self) -> Map<String, Value> {
        let v = json!({
            "dark": self.dark,
            "accent": self.accent,
            "reduceMotion": self.reduce_motion,
            "transparency": self.transparency,
            "wallpaperLight": self.wallpaper_light,
            "wallpaperDark": self.wallpaper_dark,
            "iconTheme": self.icon_theme,
        });
        match v {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The `appearance` service.
#[derive(Debug)]
struct AppearanceService {
    ctx: Context,
    /// `desktop.toml`; `None` when there is no config directory.
    path: Option<PathBuf>,
    home: Option<PathBuf>,
    /// The file's mtime when we last read or wrote it.
    seen: Mutex<Option<SystemTime>>,
    /// Serialises changes so patches leave in order.
    changes: Mutex<()>,
    /// `gsettings`, when mirroring applies (see the module docs).
    gsettings: Option<Arc<PathBuf>>,
    /// `hyprctl`, inside a Lugh session on Hyprland (see the module docs).
    hyprctl: Option<Arc<PathBuf>>,
    /// Theme and button layout the compositor's title bars last got.
    title_bars: Mutex<Option<(bool, String)>>,
}

impl AppearanceService {
    fn new(ctx: Context, path: Option<PathBuf>) -> Self {
        let seen = path.as_deref().and_then(mtime);
        let gsettings = in_lugh_session()
            .then(|| find_in_path("gsettings"))
            .flatten()
            .map(Arc::new);
        let hyprctl = (in_lugh_session()
            && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some())
        .then(|| find_in_path("hyprctl"))
        .flatten()
        .map(Arc::new);
        Self {
            ctx,
            path,
            home: std::env::var_os("HOME").map(PathBuf::from),
            seen: Mutex::new(seen),
            changes: Mutex::new(()),
            gsettings,
            hyprctl,
            title_bars: Mutex::new(None),
        }
    }

    fn view(&self) -> View {
        view_of(&self.ctx.config(), self.home.as_deref())
    }

    fn remember_mtime(&self) {
        let now = self.path.as_deref().and_then(mtime);
        match self.seen.lock() {
            Ok(mut seen) => *seen = now,
            Err(poisoned) => *poisoned.into_inner() = now,
        }
    }

    /// Changes the config, saves it and patches what changed.
    fn change(&self, f: impl FnOnce(&mut DesktopConfig)) {
        let _order = self.changes.lock();
        let before = self.view();
        let after = view_of(&self.ctx.update_config(f), self.home.as_deref());
        self.remember_mtime();
        self.publish(&before, &after);
    }

    fn publish(&self, before: &View, after: &View) {
        self.ctx
            .sink
            .patch(NAME, Value::Object(diff(&before.json(), &after.json())));
        if before.dark != after.dark {
            self.mirror_theme(after.dark);
        }
    }

    /// Re-reads `desktop.toml` if it changed on disk since we last looked.
    /// Returns whether it was read.
    fn reload(&self) -> bool {
        let _order = self.changes.lock();
        // The shell's own settings file may have changed the buttons.
        let layout = self.button_layout_command();
        self.sync_title_bars(self.view().dark, &layout[3]);
        self.run_gsettings(vec![layout]);
        let Some(path) = self.path.as_deref() else {
            return false;
        };
        let now = mtime(path);
        let unchanged = match self.seen.lock() {
            Ok(seen) => *seen == now,
            Err(poisoned) => *poisoned.into_inner() == now,
        };
        if unchanged {
            return false;
        }
        let fresh = match DesktopConfig::load(path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(%e, "desktop.toml could not be re-read; keeping the current settings");
                return false;
            }
        };
        let before = self.view();
        let after = view_of(&fresh, self.home.as_deref());
        match self.ctx.config.write() {
            Ok(mut shared) => *shared = fresh,
            Err(poisoned) => *poisoned.into_inner() = fresh,
        }
        self.remember_mtime();
        self.publish(&before, &after);
        true
    }

    /// The `gsettings` invocation for the title-bar buttons, from the
    /// shell's settings file as it is now.
    fn button_layout_command(&self) -> [String; 4] {
        let conf = shell_conf_path(self.home.as_deref())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        [
            "set".into(),
            "org.gnome.desktop.wm.preferences".into(),
            "button-layout".into(),
            button_layout(titlebar_buttons(&conf).as_deref()),
        ]
    }

    /// Tells GTK apps about the theme and the title-bar buttons.
    fn mirror_theme(&self, dark: bool) {
        let mut commands: Vec<[String; 4]> = mirror_commands(dark)
            .iter()
            .map(|c| c.map(str::to_owned))
            .collect();
        let layout = self.button_layout_command();
        self.sync_title_bars(dark, &layout[3]);
        commands.push(layout);
        self.run_gsettings(commands);
    }

    /// Records what the compositor's title bars show now.
    fn remember_title_bars(&self, dark: bool) {
        let layout = self.button_layout_command()[3].clone();
        match self.title_bars.lock() {
            Ok(mut tb) => *tb = Some((dark, layout)),
            Err(poisoned) => *poisoned.into_inner() = Some((dark, layout)),
        }
    }

    /// Re-styles Hyprland's title bars when the theme or the buttons differ
    /// from what they last got (a config reload: the Lua config reads both
    /// files). Fire and forget, like the gsettings mirror.
    fn sync_title_bars(&self, dark: bool, layout: &str) {
        let Some(hyprctl) = self.hyprctl.clone() else {
            return;
        };
        let wanted = Some((dark, layout.to_owned()));
        {
            let mut tb = match self.title_bars.lock() {
                Ok(tb) => tb,
                Err(poisoned) => poisoned.into_inner(),
            };
            if *tb == wanted {
                return;
            }
            *tb = wanted;
        }
        self.ctx.runtime.spawn(async move {
            if let Err(e) = run_quiet(&hyprctl, &["reload", "config-only"]).await {
                tracing::debug!(%e, "hyprctl reload for title bars skipped");
            }
        });
    }

    /// Runs `gsettings` invocations in order. Fire and forget.
    fn run_gsettings(&self, commands: Vec<[String; 4]>) {
        let Some(gsettings) = self.gsettings.clone() else {
            return;
        };
        self.ctx.runtime.spawn(async move {
            for args in commands {
                if let Err(e) = run_quiet(&gsettings, &args).await {
                    tracing::debug!(?args, %e, "gsettings mirror skipped");
                }
            }
        });
    }
}

impl Service for AppearanceService {
    fn name(&self) -> &'static str {
        NAME
    }

    fn state(&self) -> Value {
        let mut map = self.view().json();
        // Set by the front-end (preview: the repo's art); "" = system art.
        map.insert("wallpaperDir".into(), Value::String(String::new()));
        Value::Object(map)
    }

    fn call(&self, method: &str, a: &[Value]) -> Result<Value, CallError> {
        match method {
            "setDark" => {
                let on = args::bool(a, 0)?;
                self.change(|c| {
                    c.appearance.theme = if on { Theme::Dark } else { Theme::Light };
                });
            }
            "setAccent" => {
                let name = args::string(a, 0)?;
                let accent = Accent::from_name(&name)
                    .ok_or_else(|| CallError::BadArgs(format!("unknown accent `{name}`")))?;
                self.change(|c| c.appearance.accent = accent);
            }
            "setReduceMotion" => {
                let on = args::bool(a, 0)?;
                self.change(|c| {
                    c.appearance.reduce_motion = on;
                    // An explicit accessibility override would hide the
                    // switch's effect; hand control back to this setting.
                    c.accessibility.reduce_motion = ReduceMotion::System;
                });
            }
            "setTransparency" => {
                let on = args::bool(a, 0)?;
                self.change(|c| c.appearance.transparency = on);
            }
            "setWallpaper" => {
                let light = args::string_or_empty(a, 0);
                let dark = args::string_or_empty(a, 1);
                self.change(|c| {
                    let default = DesktopConfig::default().appearance;
                    c.appearance.wallpaper = wallpaper_setting(&light, &default.wallpaper);
                    c.appearance.wallpaper_dark = wallpaper_setting(&dark, &default.wallpaper_dark);
                });
            }
            "reload" => return Ok(Value::Bool(self.reload())),
            other => return Err(CallError::UnknownMethod(format!("{NAME}.{other}"))),
        }
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests;
