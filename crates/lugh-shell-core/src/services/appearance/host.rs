//! Pure helpers of `appearance` (wallpaper settings, the shell's title-bar
//! buttons, the `gsettings` mirror) and the host-process glue.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// What the UI should load for a `wallpaper` setting: `""` for the bundled
/// art (`lugh://…` or empty), URLs as they are, a `file://` URL for an
/// absolute path (`~/` is the home directory).
pub(super) fn wallpaper_source(setting: &str, home: Option<&Path>) -> String {
    let s = setting.trim();
    if s.is_empty() || s.starts_with("lugh://") {
        return String::new();
    }
    if s.contains("://") || s.starts_with("qrc:") {
        return s.to_owned();
    }
    let path = match (s.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(s),
    };
    if !path.is_absolute() {
        return String::new();
    }
    let mut url = String::from("file://");
    for &b in path.to_string_lossy().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            url.push(char::from(b));
        } else {
            let _ = write!(url, "%{b:02X}");
        }
    }
    url
}

/// The setting to store for what the UI passed to `setWallpaper`: a
/// `file://` URL becomes a plain path, `""` the default.
pub(super) fn wallpaper_setting(arg: &str, default: &str) -> String {
    let s = arg.trim();
    if s.is_empty() {
        return default.to_owned();
    }
    let Some(rest) = s.strip_prefix("file://") else {
        return s.to_owned();
    };
    // Percent-decode.
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| rest.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn find_in_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|p| p.is_file())
}

pub(super) fn in_lugh_session() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|d| d.split(':').any(|part| part.eq_ignore_ascii_case("lugh")))
}

/// The `gsettings` invocations that mirror the theme.
pub(super) fn mirror_commands(dark: bool) -> [[&'static str; 4]; 2] {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    [
        [
            "set",
            SCHEMA,
            "color-scheme",
            if dark { "prefer-dark" } else { "default" },
        ],
        [
            "set",
            SCHEMA,
            "gtk-theme",
            if dark { "Adwaita-dark" } else { "Adwaita" },
        ],
    ]
}

/// Title-bar buttons when the shell's settings name none (or none valid).
const DEFAULT_BUTTONS: &str = "minimize,maximize,close";

/// `[shell] titlebarButtons` from the text of `lugh-shell.conf` (a QSettings
/// INI file, which quotes values that contain commas).
pub(super) fn titlebar_buttons(conf: &str) -> Option<String> {
    let mut in_shell = false;
    let mut found = None;
    for line in conf.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_shell = line == "[shell]";
        } else if in_shell
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "titlebarButtons"
        {
            found = Some(value.trim().trim_matches('"').to_owned());
        }
    }
    found
}

/// The GTK `button-layout` for a `titlebarButtons` value: the known buttons,
/// in order, once each, on the right (the application menu, if any, left).
pub(super) fn button_layout(buttons: Option<&str>) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for b in buttons.unwrap_or(DEFAULT_BUTTONS).split(',').map(str::trim) {
        if matches!(b, "minimize" | "maximize" | "close") && !kept.contains(&b) {
            kept.push(b);
        }
    }
    if kept.is_empty() {
        return format!("appmenu:{DEFAULT_BUTTONS}");
    }
    format!("appmenu:{}", kept.join(","))
}

/// `~/.config/lugh/lugh-shell.conf` (honours `XDG_CONFIG_HOME`).
pub(super) fn shell_conf_path(home: Option<&Path>) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(".config")))?;
    Some(base.join("lugh").join("lugh-shell.conf"))
}

/// Runs `program args` with no I/O, for at most 5 s. Fire-and-forget
/// mirrors log the error at debug level.
pub(super) async fn run_quiet(program: &Path, args: &[impl AsRef<OsStr>]) -> Result<(), String> {
    let run = tokio::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    match tokio::time::timeout(Duration::from_secs(5), run).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        other => Err(format!("{other:?}")),
    }
}
