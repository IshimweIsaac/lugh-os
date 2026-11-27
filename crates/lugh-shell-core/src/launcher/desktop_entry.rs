//! A fast, forgiving parser for freedesktop `.desktop` files (Desktop Entry
//! Specification 1.5).
//!
//! Only the keys the shell uses are kept; everything else is skipped without
//! allocating. Malformed lines are ignored instead of failing the file, as
//! desktop environments do in practice. A file is rejected only when it has
//! no `[Desktop Entry]` group or no `Name`.

mod exec;
mod locale;
#[cfg(test)]
mod tests;
mod values;

use std::io;
use std::path::{Path, PathBuf};

use exec::{exec_program, is_executable};
pub use locale::Locale;
use values::{non_empty, parse_bool, set_once, split_list, unescape};

/// The `Type` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryType {
    /// `Type=Application` (also assumed when `Type` is missing).
    Application,
    /// `Type=Link`.
    Link,
    /// `Type=Directory`.
    Directory,
    /// Anything else.
    Unknown,
}

/// A `[Desktop Action id]` group listed in `Actions=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopAction {
    /// The action identifier (`new-window`).
    pub id: String,
    /// Localized `Name`.
    pub name: String,
    /// `Icon`, if any.
    pub icon: Option<String>,
    /// Raw `Exec` (field codes not expanded).
    pub exec: Option<String>,
}

/// A parsed desktop entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    /// App id: the desktop-file id without the `.desktop` suffix
    /// (`org.gnome.Nautilus`, `kde-dolphin` for `kde/dolphin.desktop`).
    pub id: String,
    /// The file this entry came from (empty when parsed from a string).
    pub path: PathBuf,
    /// `Type`.
    pub entry_type: EntryType,
    /// Localized `Name`.
    pub name: String,
    /// The plain `Name` when it differs from the localized one.
    pub untranslated_name: Option<String>,
    /// Localized `GenericName`.
    pub generic_name: Option<String>,
    /// Localized `Comment`.
    pub comment: Option<String>,
    /// Localized `Keywords`.
    pub keywords: Vec<String>,
    /// `Icon`: a theme icon name or an absolute path.
    pub icon: Option<String>,
    /// Raw `Exec` (field codes not expanded).
    pub exec: Option<String>,
    /// `TryExec`.
    pub try_exec: Option<String>,
    /// `Path` (working directory).
    pub working_dir: Option<String>,
    /// `Terminal`.
    pub terminal: bool,
    /// `NoDisplay`.
    pub no_display: bool,
    /// `Hidden` (the entry is deleted; it still shadows lower-precedence ones).
    pub hidden: bool,
    /// `OnlyShowIn`.
    pub only_show_in: Vec<String>,
    /// `NotShowIn`.
    pub not_show_in: Vec<String>,
    /// `DBusActivatable`.
    pub dbus_activatable: bool,
    /// `StartupWMClass`.
    pub startup_wm_class: Option<String>,
    /// `Categories`.
    pub categories: Vec<String>,
    /// `MimeType`.
    pub mime_types: Vec<String>,
    /// Actions listed in `Actions=` that have a group, in listed order.
    pub actions: Vec<DesktopAction>,
}

/// Why a desktop file was rejected.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    /// No `[Desktop Entry]` group.
    #[error("no [Desktop Entry] group")]
    NoDesktopEntryGroup,
    /// `[Desktop Entry]` has no `Name`.
    #[error("[Desktop Entry] has no Name")]
    MissingName,
    /// The file could not be read.
    #[error("cannot read {}: {source}", path.display())]
    Io {
        /// File that failed.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: io::Error,
    },
}

/// A localized value being collected: the best-ranked candidate so far.
#[derive(Debug, Default)]
struct Loc<T> {
    value: Option<T>,
    rank: u8,
}

impl<T> Loc<T> {
    const PLAIN: u8 = 4;

    fn offer(&mut self, rank: u8, make: impl FnOnce() -> T) {
        if self.value.is_none() || rank < self.rank {
            self.value = Some(make());
            self.rank = rank;
        }
    }
}

#[derive(Debug, Default)]
struct RawAction {
    id: String,
    name: Loc<String>,
    icon: Option<String>,
    exec: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Main,
    Action(usize),
    Other,
}

impl DesktopEntry {
    /// Parses desktop-file text. `id` is the app id (see [`DesktopEntry::id`]).
    pub fn parse(text: &str, id: &str, locale: &Locale) -> Result<Self, ParseError> {
        let mut section = Section::None;
        let mut seen_main = false;

        let mut name: Loc<String> = Loc::default();
        let mut plain_name: Option<String> = None;
        let mut generic: Loc<String> = Loc::default();
        let mut comment: Loc<String> = Loc::default();
        let mut keywords: Loc<Vec<String>> = Loc::default();
        let mut entry = Self::empty(id);
        let mut action_ids: Vec<String> = Vec::new();
        let mut raw_actions: Vec<RawAction> = Vec::new();

        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(group) = line.strip_prefix('[') {
                let group = group.strip_suffix(']').unwrap_or(group);
                section = if group == "Desktop Entry" {
                    if seen_main {
                        Section::Other // a second main group is ignored
                    } else {
                        seen_main = true;
                        Section::Main
                    }
                } else if let Some(aid) = group.strip_prefix("Desktop Action ") {
                    raw_actions.push(RawAction {
                        id: aid.trim().to_owned(),
                        ..RawAction::default()
                    });
                    Section::Action(raw_actions.len() - 1)
                } else {
                    Section::Other
                };
                continue;
            }
            if matches!(section, Section::None | Section::Other) {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim_end();
            let value = value.trim_start();
            let (base, key_locale) = match key.split_once('[') {
                Some((b, rest)) => (b, Some(rest.strip_suffix(']').unwrap_or(rest))),
                None => (key, None),
            };
            let rank = match key_locale {
                None => Loc::<()>::PLAIN,
                Some(l) => match locale.rank(l) {
                    Some(r) => r,
                    None => continue, // another language
                },
            };

            if let Section::Action(i) = section {
                let a = &mut raw_actions[i];
                match base {
                    "Name" => a.name.offer(rank, || unescape(value)),
                    "Icon" if key_locale.is_none() => a.icon = non_empty(unescape(value)),
                    "Exec" if key_locale.is_none() => a.exec = non_empty(unescape(value)),
                    _ => {}
                }
                continue;
            }

            match base {
                "Name" => {
                    if key_locale.is_none() && plain_name.is_none() {
                        plain_name = Some(unescape(value));
                    }
                    name.offer(rank, || unescape(value));
                }
                "GenericName" => generic.offer(rank, || unescape(value)),
                "Comment" => comment.offer(rank, || unescape(value)),
                "Keywords" => keywords.offer(rank, || split_list(value)),
                _ if key_locale.is_some() => {}
                "Type" => {
                    entry.entry_type = match value {
                        "Application" => EntryType::Application,
                        "Link" => EntryType::Link,
                        "Directory" => EntryType::Directory,
                        _ => EntryType::Unknown,
                    }
                }
                "Icon" => set_once(&mut entry.icon, value),
                "Exec" => set_once(&mut entry.exec, value),
                "TryExec" => set_once(&mut entry.try_exec, value),
                "Path" => set_once(&mut entry.working_dir, value),
                "StartupWMClass" => set_once(&mut entry.startup_wm_class, value),
                "Terminal" => entry.terminal = parse_bool(value),
                "NoDisplay" => entry.no_display = parse_bool(value),
                "Hidden" => entry.hidden = parse_bool(value),
                "DBusActivatable" => entry.dbus_activatable = parse_bool(value),
                "OnlyShowIn" => entry.only_show_in = split_list(value),
                "NotShowIn" => entry.not_show_in = split_list(value),
                "Categories" => entry.categories = split_list(value),
                "MimeType" => entry.mime_types = split_list(value),
                "Actions" => action_ids = split_list(value),
                _ => {}
            }
        }

        if !seen_main {
            return Err(ParseError::NoDesktopEntryGroup);
        }
        entry.name = name
            .value
            .filter(|n| !n.is_empty())
            .ok_or(ParseError::MissingName)?;
        entry.untranslated_name = plain_name.filter(|p| *p != entry.name && !p.is_empty());
        entry.generic_name = generic.value.filter(|g| !g.is_empty());
        entry.comment = comment.value.filter(|c| !c.is_empty());
        entry.keywords = keywords.value.unwrap_or_default();
        entry.actions = action_ids
            .iter()
            .filter_map(|aid| {
                let pos = raw_actions.iter().position(|a| a.id == *aid)?;
                let a = raw_actions.swap_remove(pos);
                Some(DesktopAction {
                    id: a.id,
                    name: a.name.value?,
                    icon: a.icon,
                    exec: a.exec,
                })
            })
            .collect();
        Ok(entry)
    }

    /// Reads and parses a desktop file.
    pub fn parse_file(path: &Path, id: &str, locale: &Locale) -> Result<Self, ParseError> {
        let text = std::fs::read_to_string(path).map_err(|source| ParseError::Io {
            path: path.to_owned(),
            source,
        })?;
        let mut entry = Self::parse(&text, id, locale)?;
        entry.path = path.to_owned();
        Ok(entry)
    }

    fn empty(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            path: PathBuf::new(),
            entry_type: EntryType::Application,
            name: String::new(),
            untranslated_name: None,
            generic_name: None,
            comment: None,
            keywords: Vec::new(),
            icon: None,
            exec: None,
            try_exec: None,
            working_dir: None,
            terminal: false,
            no_display: false,
            hidden: false,
            only_show_in: Vec::new(),
            not_show_in: Vec::new(),
            dbus_activatable: false,
            startup_wm_class: None,
            categories: Vec::new(),
            mime_types: Vec::new(),
            actions: Vec::new(),
        }
    }

    /// Whether the launcher should list this entry in a session whose desktop
    /// names are `desktops` (`["Lugh", …]` from `XDG_CURRENT_DESKTOP`).
    /// Does not check `TryExec` (see [`DesktopEntry::try_exec_ok`]).
    pub fn should_show(&self, desktops: &[String]) -> bool {
        let in_session = |list: &[String]| {
            list.iter()
                .any(|d| desktops.iter().any(|s| s.eq_ignore_ascii_case(d)))
        };
        !self.hidden
            && !self.no_display
            && self.entry_type == EntryType::Application
            && (self.exec.is_some() || self.dbus_activatable)
            && (self.only_show_in.is_empty() || in_session(&self.only_show_in))
            && !in_session(&self.not_show_in)
    }

    /// False when `TryExec` names a program that is not installed: an
    /// absolute path that is not an executable file, or a name found in none
    /// of `path_dirs`.
    pub fn try_exec_ok(&self, path_dirs: &[PathBuf]) -> bool {
        let Some(prog) = self.try_exec.as_deref() else {
            return true;
        };
        let p = Path::new(prog);
        if p.is_absolute() {
            return is_executable(p);
        }
        path_dirs.iter().any(|d| is_executable(&d.join(p)))
    }

    /// The program an `Exec` line runs, as a bare name: skips `env` and its
    /// assignments, and resolves `flatpak run` to `--command=` or the app id.
    pub fn exec_program(&self) -> Option<&str> {
        exec_program(self.exec.as_deref()?)
    }
}
