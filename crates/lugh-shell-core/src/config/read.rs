//! Lenient parsing: each invalid key falls back to its default with a warning.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use super::render::{inline, key_text};
use super::{
    Accessibility, AppNotifications, Appearance, Bar, Bindings, ConfigWarning, DOCK_ICON_SIZES,
    Desktop, DesktopConfig, Dock, Notifications, POPUP_TIMEOUTS_MS, ReduceMotion, SCHEMA_VERSION,
};

impl DesktopConfig {
    pub(super) fn from_table(raw: Table, w: &mut Vec<ConfigWarning>) -> Self {
        let d = Self::default();
        let schema = match raw.get("schema") {
            None => SCHEMA_VERSION,
            Some(Value::Integer(n)) if *n >= 1 => {
                let n = u32::try_from(*n).unwrap_or(u32::MAX);
                if n > SCHEMA_VERSION {
                    warn(
                        w,
                        "schema",
                        format!(
                            "schema {n} is newer than {SCHEMA_VERSION}; reading the keys this version knows"
                        ),
                    );
                }
                n
            }
            Some(v) => {
                warn(
                    w,
                    "schema",
                    format!("invalid value {}, using {SCHEMA_VERSION}", inline(v)),
                );
                SCHEMA_VERSION
            }
        };

        let mut s = Section::new(&raw, "appearance", w);
        let appearance = Appearance {
            theme: s.value("theme", d.appearance.theme),
            accent: s.value("accent", d.appearance.accent),
            wallpaper: s.value("wallpaper", d.appearance.wallpaper),
            wallpaper_dark: s.value("wallpaper_dark", d.appearance.wallpaper_dark),
            icon_theme: s.value("icon_theme", d.appearance.icon_theme),
            transparency: s.value("transparency", d.appearance.transparency),
            reduce_motion: s.value("reduce_motion", d.appearance.reduce_motion),
        };

        let mut s = Section::new(&raw, "desktop", w);
        let desktop = Desktop {
            mode: s.value("mode", d.desktop.mode),
            window_buttons: s.value("window_buttons", d.desktop.window_buttons),
        };

        let mut s = Section::new(&raw, "dock", w);
        let dock = Dock {
            autohide: s.value("autohide", d.dock.autohide),
            magnify: s.value("magnify", d.dock.magnify),
            icon_size: s.ranged("icon_size", d.dock.icon_size, DOCK_ICON_SIZES),
            pinned: s.strings("pinned", d.dock.pinned),
        };

        let mut s = Section::new(&raw, "bar", w);
        let bar = Bar {
            show_date: s.value("show_date", d.bar.show_date),
            clock_24h: s.value("clock_24h", d.bar.clock_24h),
            show_battery_percent: s.value("show_battery_percent", d.bar.show_battery_percent),
        };

        let mut s = Section::new(&raw, "notifications", w);
        let dnd_key = if s.has("do_not_disturb") {
            "do_not_disturb"
        } else {
            "dnd"
        };
        let notifications = Notifications {
            do_not_disturb: s.value(dnd_key, d.notifications.do_not_disturb),
            popup_timeout_ms: s.ranged(
                "popup_timeout_ms",
                d.notifications.popup_timeout_ms,
                POPUP_TIMEOUTS_MS,
            ),
            per_app: s.per_app("per_app"),
        };

        let mut s = Section::new(&raw, "accessibility", w);
        let reduce_motion = match s.get("reduce_motion") {
            Some(Value::Boolean(true)) => ReduceMotion::On,
            Some(Value::Boolean(false)) => ReduceMotion::Off,
            _ => s.value("reduce_motion", d.accessibility.reduce_motion),
        };
        let accessibility = Accessibility {
            reduce_motion,
            large_text: s.value("large_text", d.accessibility.large_text),
            high_contrast: s.value("high_contrast", d.accessibility.high_contrast),
        };

        let mut s = Section::new(&raw, "bindings", w);
        let bindings = Bindings {
            lugh: s.string_map("lugh", d.bindings.lugh),
            focus: s.string_map("focus", d.bindings.focus),
            user: s.string_map("user", d.bindings.user),
        };

        Self {
            schema,
            appearance,
            desktop,
            dock,
            bar,
            notifications,
            accessibility,
            bindings,
            raw,
        }
    }
}

fn warn(w: &mut Vec<ConfigWarning>, key: &str, message: String) {
    w.push(ConfigWarning {
        key: key.to_owned(),
        message,
    });
}

/// Lenient reader for one section.
struct Section<'a> {
    name: &'static str,
    table: Option<&'a Table>,
    warnings: &'a mut Vec<ConfigWarning>,
}

impl<'a> Section<'a> {
    fn new(root: &'a Table, name: &'static str, warnings: &'a mut Vec<ConfigWarning>) -> Self {
        let table = match root.get(name) {
            None => None,
            Some(Value::Table(t)) => Some(t),
            Some(v) => {
                warn(
                    warnings,
                    name,
                    format!("expected a table, found {}; using defaults", inline(v)),
                );
                None
            }
        };
        Self {
            name,
            table,
            warnings,
        }
    }

    fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        self.table?.get(key)
    }

    fn warn(&mut self, key: &str, message: String) {
        warn(self.warnings, &format!("{}.{key}", self.name), message);
    }

    fn invalid<T: Serialize>(&mut self, key: &str, v: &Value, default: &T) {
        let default =
            Value::try_from(default).map_or_else(|_| "the default".to_owned(), |d| inline(&d));
        self.warn(key, format!("invalid value {}, using {default}", inline(v)));
    }

    fn value<T: DeserializeOwned + Serialize>(&mut self, key: &str, default: T) -> T {
        let Some(v) = self.get(key) else {
            return default;
        };
        match v.clone().try_into::<T>() {
            Ok(x) => x,
            Err(_) => {
                self.invalid(key, v, &default);
                default
            }
        }
    }

    fn ranged(&mut self, key: &str, default: u32, range: std::ops::RangeInclusive<u32>) -> u32 {
        let Some(v) = self.get(key) else {
            return default;
        };
        let Value::Integer(n) = v else {
            self.invalid(key, v, &default);
            return default;
        };
        let (lo, hi) = (i64::from(*range.start()), i64::from(*range.end()));
        let clamped = (*n).clamp(lo, hi);
        if clamped != *n {
            self.warn(key, format!("{n} is outside {lo}..={hi}, using {clamped}"));
        }
        u32::try_from(clamped).unwrap_or(default)
    }

    fn strings(&mut self, key: &str, default: Vec<String>) -> Vec<String> {
        let Some(v) = self.get(key) else {
            return default;
        };
        let Value::Array(items) = v else {
            self.invalid(key, v, &default);
            return default;
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Value::String(s) => out.push(s.clone()),
                other => self.warn(key, format!("ignoring non-string entry {}", inline(other))),
            }
        }
        out
    }

    fn string_map(
        &mut self,
        key: &str,
        default: BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let Some(v) = self.get(key) else {
            return default;
        };
        let Value::Table(t) = v else {
            self.invalid(key, v, &default);
            return default;
        };
        let mut out = BTreeMap::new();
        for (k, v) in t {
            match v {
                Value::String(s) => {
                    out.insert(k.clone(), s.clone());
                }
                other => self.warn(
                    &format!("{key}.{}", key_text(k)),
                    format!("ignoring non-string value {}", inline(other)),
                ),
            }
        }
        out
    }

    fn per_app(&mut self, key: &str) -> BTreeMap<String, AppNotifications> {
        let mut out = BTreeMap::new();
        let Some(v) = self.get(key) else {
            return out;
        };
        let Value::Table(t) = v else {
            self.invalid(key, v, &out);
            return out;
        };
        for (app, entry) in t {
            let entry_key = format!("{key}.{}", key_text(app));
            let Value::Table(e) = entry else {
                self.warn(
                    &entry_key,
                    format!("expected a table, found {}", inline(entry)),
                );
                continue;
            };
            let banners = match e.get("banners") {
                None => true,
                Some(Value::Boolean(b)) => *b,
                Some(other) => {
                    self.warn(
                        &format!("{entry_key}.banners"),
                        format!("invalid value {}, using true", inline(other)),
                    );
                    true
                }
            };
            out.insert(app.clone(), AppNotifications { banners });
        }
        out
    }
}
