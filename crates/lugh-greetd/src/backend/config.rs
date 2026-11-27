//! Start-up inputs: the greeter config, keyboard layouts, host name,
//! wallpaper and demo users.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::users::{self, UserEntry};

/// `/etc/lugh/greeter.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GreeterConfig {
    /// Show a username field instead of the user list.
    pub hide_users: bool,
}

impl GreeterConfig {
    /// Parses the file's text; anything wrong gives the default.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        toml::from_str(text).unwrap_or_default()
    }
}

/// XKB layouts: `$XKB_DEFAULT_LAYOUT` (what cage uses), else `XKBLAYOUT` in
/// the text of `/etc/default/keyboard`, else `us`.
#[must_use]
pub fn parse_layouts(env: Option<&str>, keyboard_file: Option<&str>) -> Vec<String> {
    let split = |list: &str| -> Vec<String> {
        list.split(',')
            .map(|s| s.trim().trim_matches('"').trim_matches('\'').trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let from_env = env.map(split).unwrap_or_default();
    if !from_env.is_empty() {
        return from_env;
    }
    let from_file = keyboard_file
        .and_then(|text| {
            text.lines()
                .filter_map(|line| line.trim().strip_prefix("XKBLAYOUT="))
                .next_back()
        })
        .map(split)
        .unwrap_or_default();
    if from_file.is_empty() {
        vec!["us".to_owned()]
    } else {
        from_file
    }
}

pub(super) fn demo_users() -> Vec<UserEntry> {
    [
        ("amara", "Amara Nkusi"),
        ("jeanpaul", "Jean-Paul Habimana"),
        ("keza", "Keza Uwase"),
    ]
    .into_iter()
    .map(|(user, real)| UserEntry {
        user_name: user.to_owned(),
        real_name: real.to_owned(),
        avatar: String::new(),
    })
    .collect()
}

pub(super) fn host_name() -> String {
    ["/proc/sys/kernel/hostname", "/etc/hostname"]
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .map(|text| text.trim().to_owned())
        .find(|name| !name.is_empty())
        .unwrap_or_default()
}

pub(super) fn wallpaper(state_dir: &Path) -> String {
    [
        "wallpaper.jpg",
        "wallpaper.png",
        "wallpaper.webp",
        "wallpaper",
    ]
    .iter()
    .map(|name| state_dir.join(name))
    .find(|path| path.is_file() && fs::File::open(path).is_ok())
    .map(|path| users::file_url(&path))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        assert_eq!(parse_layouts(Some("us,fr"), None), ["us", "fr"]);
        assert_eq!(parse_layouts(Some(" "), Some("XKBLAYOUT=\"de\"\n")), ["de"]);
        assert_eq!(
            parse_layouts(
                None,
                Some("# x\nXKBMODEL=\"pc105\"\nXKBLAYOUT=\"us, rw\"\n")
            ),
            ["us", "rw"]
        );
        assert_eq!(parse_layouts(None, Some("XKBLAYOUT=\"\"\n")), ["us"]);
        assert_eq!(parse_layouts(None, None), ["us"]);
    }

    #[test]
    fn config() {
        assert!(GreeterConfig::parse("hide_users = true\n").hide_users);
        assert!(!GreeterConfig::parse("").hide_users);
        assert!(!GreeterConfig::parse("hide_users = \"yes\"").hide_users);
        assert!(!GreeterConfig::parse("\0 not toml [[[").hide_users);
        assert!(GreeterConfig::parse("other = 1\nhide_users = true").hide_users);
    }
}
