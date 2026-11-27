//! Discovery: XDG data dirs, session desktop names, and the parallel scan of
//! `.desktop` files.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::desktop_entry::{DesktopEntry, Locale, ParseError};
use super::DESKTOP_NAME;

/// Session desktop names: `XDG_CURRENT_DESKTOP` (colon-separated) plus `Lugh`.
pub(super) fn desktops_from(current: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = current
        .unwrap_or("")
        .split(':')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if !v.iter().any(|d| d.eq_ignore_ascii_case(DESKTOP_NAME)) {
        v.push(DESKTOP_NAME.to_owned());
    }
    v
}

pub(super) fn data_dirs(
    data_home: Option<OsString>,
    data_dirs: Option<OsString>,
    home: Option<OsString>,
) -> Vec<PathBuf> {
    let absolute = |p: PathBuf| p.is_absolute().then_some(p);
    let home = home.map(PathBuf::from).and_then(absolute);
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Some(h) = data_home
        .map(PathBuf::from)
        .and_then(absolute)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")))
    {
        bases.push(h);
    }
    let system: Vec<PathBuf> = data_dirs
        .filter(|d| !d.is_empty())
        .map(|d| std::env::split_paths(&d).filter_map(absolute).collect())
        .unwrap_or_else(|| vec!["/usr/local/share".into(), "/usr/share".into()]);
    bases.extend(system);
    if let Some(h) = &home {
        bases.push(h.join(".local/share/flatpak/exports/share"));
    }
    bases.push("/var/lib/flatpak/exports/share".into());

    let mut seen = HashSet::new();
    bases
        .into_iter()
        .map(|b| b.join("applications"))
        .filter(|d| seen.insert(d.clone()))
        .collect()
}

/// Parses `files` in order, on several threads when there are many (reading
/// and parsing is I/O- and allocation-bound and fully independent per file).
pub(super) fn parse_all(
    files: &[(String, PathBuf)],
    locale: &Locale,
) -> Vec<Result<DesktopEntry, ParseError>> {
    let parse = |(id, path): &(String, PathBuf)| DesktopEntry::parse_file(path, id, locale);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    if files.len() < 256 || threads < 2 {
        return files.iter().map(parse).collect();
    }
    let chunk = files.len().div_ceil(threads);
    std::thread::scope(|s| {
        let handles: Vec<_> = files
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().map(parse).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

pub(super) fn mtime(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).and_then(|m| m.modified()).ok()
}

/// Walks `dir` recursively, collecting `(desktop-file id, path)` and each
/// directory's mtime stamp (missing dirs are stamped `None`).
pub(super) fn collect_desktop_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
    stamps: &mut Vec<(PathBuf, Option<SystemTime>)>,
) {
    stamps.push((dir.to_owned(), mtime(dir)));
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let path = ent.path();
        let is_dir = match ent.file_type() {
            Ok(t) if t.is_symlink() => path.is_dir(),
            Ok(t) => t.is_dir(),
            Err(_) => continue,
        };
        if is_dir {
            collect_desktop_files(root, &path, out, stamps);
            continue;
        }
        let Some(rel) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
            continue;
        };
        if let Some(stem) = rel.strip_suffix(".desktop") {
            out.push((stem.replace('/', "-"), path.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_precedence() {
        let dirs = data_dirs(
            Some("/home/u/.local/share".into()),
            Some("/usr/share:relative:/usr/local/share:/usr/share".into()),
            Some("/home/u".into()),
        );
        let s: Vec<_> = dirs.iter().map(|d| d.to_str().unwrap()).collect();
        assert_eq!(
            s,
            [
                "/home/u/.local/share/applications",
                "/usr/share/applications",
                "/usr/local/share/applications",
                "/home/u/.local/share/flatpak/exports/share/applications",
                "/var/lib/flatpak/exports/share/applications",
            ]
        );
        let defaults = data_dirs(None, None, Some("/h".into()));
        assert_eq!(defaults[0], PathBuf::from("/h/.local/share/applications"));
        assert_eq!(defaults[1], PathBuf::from("/usr/local/share/applications"));
        assert_eq!(defaults[2], PathBuf::from("/usr/share/applications"));
    }

    #[test]
    fn desktop_names() {
        assert_eq!(
            desktops_from(Some("Hyprland:GNOME")),
            ["Hyprland", "GNOME", "Lugh"]
        );
        assert_eq!(desktops_from(Some("lugh")), ["lugh"]);
        assert_eq!(desktops_from(None), ["Lugh"]);
    }
}
