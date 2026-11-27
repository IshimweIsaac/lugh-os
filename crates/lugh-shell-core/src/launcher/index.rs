//! The installed-apps index: desktop entries from the XDG data directories,
//! with desktop-file ids, first-wins shadowing and visibility filtering, plus
//! the precomputed match haystacks the search uses.

mod haystack;
mod scan;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::SystemTime;

use super::desktop_entry::{DesktopEntry, Locale};
use super::fold;
pub(crate) use haystack::{FieldKind, Haystack, char_mask};
use scan::{collect_desktop_files, data_dirs, desktops_from, mtime, parse_all};

/// Desktop name Lugh adds to `XDG_CURRENT_DESKTOP` for `OnlyShowIn`/`NotShowIn`.
const DESKTOP_NAME: &str = "Lugh";

/// Installed applications, in a stable order (by folded name, then id).
#[derive(Debug)]
pub struct AppIndex {
    dirs: Vec<PathBuf>,
    desktops: Vec<String>,
    locale: Locale,
    path_dirs: Vec<PathBuf>,
    entries: Vec<DesktopEntry>,
    hay: Vec<Haystack>,
    by_id: HashMap<String, usize>,
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
    generation: u64,
}

impl AppIndex {
    /// Scans `dirs` (each an `…/applications` directory, highest precedence
    /// first). `desktops` are the session's desktop names for
    /// `OnlyShowIn`/`NotShowIn`; `TryExec` is resolved against `$PATH`.
    pub fn new(dirs: Vec<PathBuf>, locale: Locale, desktops: Vec<String>) -> Self {
        let path_dirs = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let mut index = Self {
            dirs,
            desktops,
            locale,
            path_dirs,
            entries: Vec::new(),
            hay: Vec::new(),
            by_id: HashMap::new(),
            stamps: Vec::new(),
            generation: 0,
        };
        index.scan();
        index
    }

    /// The session index: [`AppIndex::data_dirs_from_env`], the locale from
    /// `LC_ALL`/`LC_MESSAGES`/`LANG`, and the desktop names from
    /// `XDG_CURRENT_DESKTOP` plus `Lugh`.
    pub fn from_env() -> Self {
        Self::new(
            Self::data_dirs_from_env(),
            Locale::from_env(),
            desktops_from(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref()),
        )
    }

    /// An index over ready-made entries (synthetic data, tests). Duplicate
    /// ids keep the first; no visibility filtering is applied.
    pub fn from_entries(entries: Vec<DesktopEntry>) -> Self {
        let mut index = Self {
            dirs: Vec::new(),
            desktops: vec![DESKTOP_NAME.to_owned()],
            locale: Locale::untranslated(),
            path_dirs: Vec::new(),
            entries: Vec::new(),
            hay: Vec::new(),
            by_id: HashMap::new(),
            stamps: Vec::new(),
            generation: 0,
        };
        let mut seen = HashSet::new();
        let entries = entries
            .into_iter()
            .filter(|e| seen.insert(e.id.clone()))
            .collect();
        index.install(entries);
        index
    }

    /// The `applications` directories in XDG precedence order:
    /// `$XDG_DATA_HOME` (default `~/.local/share`), then each of
    /// `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`), then the
    /// Flatpak export dirs (user, system) if `XDG_DATA_DIRS` lacks them.
    pub fn data_dirs_from_env() -> Vec<PathBuf> {
        data_dirs(
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os("XDG_DATA_DIRS"),
            std::env::var_os("HOME"),
        )
    }

    /// All visible entries.
    pub fn entries(&self) -> &[DesktopEntry] {
        &self.entries
    }

    /// The entry with this app id (`firefox`; a `.desktop` suffix is accepted).
    pub fn get(&self, id: &str) -> Option<&DesktopEntry> {
        self.position(id).map(|i| &self.entries[i])
    }

    /// Number of visible entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no app is installed (or no dir was readable).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The scanned directories, highest precedence first.
    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }

    /// Bumped every time the entries change.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Re-scans when any scanned directory (or subdirectory) appeared,
    /// disappeared or changed its modification time, which covers package
    /// installs, removals and atomic replacements. Returns whether the index
    /// changed. Cheap when nothing changed (one `stat` per directory); call it
    /// when the launcher opens, or from a file-watcher in the shell.
    pub fn rescan(&mut self) -> bool {
        let fresh = self.stamps.iter().all(|(dir, stamp)| mtime(dir) == *stamp);
        if fresh && !self.stamps.is_empty() {
            return false;
        }
        if self.dirs.is_empty() {
            return false;
        }
        self.scan();
        true
    }

    pub(crate) fn position(&self, id: &str) -> Option<usize> {
        let id = id.strip_suffix(".desktop").unwrap_or(id);
        self.by_id.get(id).copied()
    }

    pub(crate) fn haystacks(&self) -> &[Haystack] {
        &self.hay
    }

    fn scan(&mut self) {
        let mut stamps = Vec::new();
        let mut files = Vec::new();
        for dir in &self.dirs {
            let start = files.len();
            collect_desktop_files(dir, dir, &mut files, &mut stamps);
            files[start..].sort_unstable();
        }
        let parsed = parse_all(&files, &self.locale);
        let mut seen: HashSet<&str> = HashSet::with_capacity(files.len());
        let mut entries = Vec::with_capacity(files.len());
        for ((id, path), result) in files.iter().zip(parsed) {
            if seen.contains(id.as_str()) {
                continue; // shadowed by a higher-precedence dir
            }
            match result {
                Ok(e) => {
                    seen.insert(id);
                    if e.should_show(&self.desktops) && e.try_exec_ok(&self.path_dirs) {
                        entries.push(e);
                    }
                }
                // A broken file does not shadow lower-precedence ones.
                Err(err) => tracing::debug!(path = %path.display(), %err, "skipping desktop file"),
            }
        }
        self.stamps = stamps;
        self.install(entries);
    }

    fn install(&mut self, mut entries: Vec<DesktopEntry>) {
        let mut keyed: Vec<(String, DesktopEntry)> =
            entries.drain(..).map(|e| (fold(&e.name), e)).collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
        self.entries = keyed.into_iter().map(|(_, e)| e).collect();
        self.hay = self.entries.iter().map(Haystack::new).collect();
        self.by_id = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();
        self.generation += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn write(dir: &Path, rel: &str, body: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn app(name: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={name}\n")
    }

    fn index(dirs: &[&Path]) -> AppIndex {
        AppIndex::new(
            dirs.iter().map(|d| d.to_path_buf()).collect(),
            Locale::untranslated(),
            vec!["Lugh".into()],
        )
    }

    #[test]
    fn ids_from_subdirs_and_shadowing() {
        let user = tempfile::tempdir().unwrap();
        let sys = tempfile::tempdir().unwrap();
        write(sys.path(), "firefox.desktop", &app("Firefox"));
        write(sys.path(), "kde/dolphin.desktop", &app("Dolphin"));
        write(sys.path(), "gone.desktop", &app("Gone"));
        write(sys.path(), "readme.txt", "not a desktop file");
        write(user.path(), "firefox.desktop", &app("My Firefox"));
        write(
            user.path(),
            "gone.desktop",
            "[Desktop Entry]\nName=Gone\nHidden=true\n",
        );

        let idx = index(&[user.path(), sys.path()]);
        let ids: Vec<_> = idx.entries().iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["kde-dolphin", "firefox"]);
        assert_eq!(idx.get("firefox").unwrap().name, "My Firefox");
        assert_eq!(idx.get("firefox.desktop").unwrap().name, "My Firefox");
        assert!(
            idx.get("gone").is_none(),
            "Hidden=true masks the system entry"
        );
        assert_eq!(idx.len(), 2);
    }

    #[test]
    fn filters_nodisplay_onlyshowin_tryexec() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.desktop", &app("A"));
        write(
            d.path(),
            "b.desktop",
            &format!("{}NoDisplay=true\n", app("B")),
        );
        write(
            d.path(),
            "c.desktop",
            &format!("{}OnlyShowIn=KDE;\n", app("C")),
        );
        write(
            d.path(),
            "d.desktop",
            &format!("{}TryExec=/nonexistent/lugh-x\n", app("D")),
        );
        write(
            d.path(),
            "e.desktop",
            &format!("{}OnlyShowIn=Lugh;\n", app("E")),
        );
        write(d.path(), "broken.desktop", "garbage");
        let idx = index(&[d.path()]);
        let ids: Vec<_> = idx.entries().iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["a", "e"]);
    }

    #[test]
    fn broken_high_precedence_file_does_not_shadow() {
        let user = tempfile::tempdir().unwrap();
        let sys = tempfile::tempdir().unwrap();
        write(user.path(), "x.desktop", "not valid");
        write(sys.path(), "x.desktop", &app("X"));
        assert_eq!(index(&[user.path(), sys.path()]).len(), 1);
    }

    #[test]
    fn rescan_detects_changes() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.desktop", &app("A"));
        let other = tempfile::tempdir().unwrap();
        let missing = other.path().join("later");
        let mut idx = index(&[d.path(), &missing]);
        assert_eq!(idx.len(), 1);
        let generation = idx.generation();
        assert!(!idx.rescan());
        write(&missing, "b.desktop", &app("B"));
        assert!(idx.rescan());
        assert_eq!(idx.len(), 2);
        assert!(idx.generation() > generation);
        assert!(!idx.rescan());
    }
}
