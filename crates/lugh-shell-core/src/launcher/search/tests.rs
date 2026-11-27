use super::super::desktop_entry::{DesktopEntry, Locale};
use super::*;

const DAY: u64 = 86_400;
const NOW: u64 = 1_000 * DAY;

fn entry(id: &str, name: &str, generic: &str, keywords: &str, cats: &str) -> DesktopEntry {
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nGenericName={generic}\nKeywords={keywords}\nCategories={cats}\nExec={id} %U\nIcon={id}\n"
    );
    DesktopEntry::parse(&text, id, &Locale::untranslated()).unwrap()
}

fn sample() -> AppIndex {
    AppIndex::from_entries(vec![
        entry(
            "firefox",
            "Firefox",
            "Web Browser",
            "internet;web;browser;",
            "Network;WebBrowser;",
        ),
        entry(
            "lugh-files",
            "Files",
            "File Manager",
            "folder;explorer;",
            "System;FileManager;",
        ),
        entry(
            "org.codeberg.dnkl.foot",
            "Foot",
            "Terminal",
            "shell;console;",
            "System;TerminalEmulator;",
        ),
        entry(
            "vlc",
            "VLC",
            "Media Player",
            "video;music;movie;",
            "AudioVideo;Player;",
        ),
        entry(
            "lugh-settings",
            "Settings",
            "System Settings",
            "preferences;",
            "Settings;",
        ),
        entry(
            "lugh-store",
            "Store",
            "App Store",
            "install;apps;",
            "PackageManager;",
        ),
        entry(
            "featherpad",
            "FeatherPad",
            "Text Editor",
            "txt;",
            "Utility;TextEditor;",
        ),
        entry("vim", "Vim", "Text Editor", "", "Utility;TextEditor;"),
        entry(
            "lugh-tasks",
            "Tasks",
            "Task Manager",
            "processes;",
            "System;Monitor;",
        ),
        entry(
            "fileroller",
            "File Roller",
            "Archive Manager",
            "zip;",
            "Archiving;",
        ),
        entry("filezilla", "FileZilla", "FTP Client", "ftp;", "Network;"),
        entry("profile", "Profile Settings", "", "", "Settings;"),
        entry("firewall", "Firewall", "Firewall Settings", "", "Settings;"),
    ])
}

fn launcher() -> Launcher {
    Launcher::new(sample(), History::in_memory())
}

fn titles(r: &[SearchResult]) -> Vec<&str> {
    r.iter().map(|r| r.title.as_str()).collect()
}

fn app_ids(r: &[SearchResult]) -> Vec<&str> {
    r.iter()
        .filter(|r| r.kind == ResultKind::App)
        .map(|r| r.target.as_str())
        .collect()
}

#[test]
fn exact_beats_prefix_beats_fuzzy() {
    let mut l = launcher();
    let r = l.search_at("files", 10, NOW);
    assert_eq!(
        r[0].target,
        "lugh-files",
        "exact name first: {:?}",
        titles(&r)
    );
    let r = l.search_at("file", 10, NOW);
    let ids = app_ids(&r);
    let pos = |id| ids.iter().position(|x| *x == id).unwrap();
    assert!(
        pos("fileroller") < pos("profile"),
        "word-start prefix above fuzzy: {ids:?}"
    );
    assert!(pos("filezilla") < pos("profile"), "{ids:?}");

    let r = l.search_at("fire", 10, NOW);
    assert_eq!(app_ids(&r)[..2], ["firefox", "firewall"]);

    let r = l.search_at("ffx", 10, NOW);
    assert_eq!(app_ids(&r)[0], "firefox", "fuzzy still finds it");
}

#[test]
fn secondary_fields_match() {
    let mut l = launcher();
    assert_eq!(app_ids(&l.search_at("browser", 5, NOW))[0], "firefox");
    assert_eq!(app_ids(&l.search_at("movie", 5, NOW))[0], "vlc");
    assert_eq!(
        app_ids(&l.search_at("terminal", 5, NOW))[0],
        "org.codeberg.dnkl.foot"
    );
    let r = l.search_at("vlc", 5, NOW);
    assert_eq!(r[0].subtitle, "Media Player");
    assert_eq!(r[0].icon, "vlc");
    assert_eq!(r[0].group, "Apps");
}

#[test]
fn multi_word_across_fields() {
    let mut l = launcher();
    assert_eq!(
        app_ids(&l.search_at("firefox browser", 5, NOW)),
        ["firefox"]
    );
    assert_eq!(app_ids(&l.search_at("web brow", 5, NOW))[0], "firefox");
}

#[test]
fn frequency_and_recency_reorder() {
    let mut l = launcher();
    // "fi": Files, FileZilla, File Roller, Firefox, Firewall all prefix-match.
    let before = app_ids(&l.search_at("fi", 10, NOW))[0].to_owned();
    assert_eq!(before, "fileroller", "alphabetical among equals");
    for _ in 0..10 {
        l.history.record("firewall", NOW - DAY).unwrap();
    }
    assert_eq!(app_ids(&l.search_at("fi", 10, NOW))[0], "firewall");

    // Same count, different age: the recent one wins.
    let mut l = launcher();
    for _ in 0..5 {
        l.history.record("filezilla", NOW - 60 * DAY).unwrap();
        l.history.record("firefox", NOW - DAY).unwrap();
    }
    let ids = app_ids(&l.search_at("fi", 10, NOW)).join(",");
    assert!(ids.starts_with("firefox,filezilla"), "{ids}");
}

#[test]
fn usage_does_not_beat_exact_name() {
    let mut l = launcher();
    for _ in 0..100 {
        l.history.record("filezilla", NOW).unwrap();
    }
    assert_eq!(app_ids(&l.search_at("files", 5, NOW))[0], "lugh-files");
}

#[test]
fn narrowing_matches_full_search() {
    let mut typed = launcher();
    let mut fresh = launcher();
    for q in [
        "f", "fi", "fil", "file", "file ", "file m", "file ma", "fi", "x", "xz",
    ] {
        let a = typed.search_at(q, 50, NOW);
        fresh.narrowing.valid = false;
        let b = fresh.search_at(q, 50, NOW);
        assert_eq!(a, b, "query {q:?}");
    }
}

#[test]
fn aliases() {
    let mut l = launcher();
    let r = l.search_at("control panel", 5, NOW);
    assert_eq!(r[0].target, "lugh-settings");
    assert_eq!(r[0].subtitle, "Matches ‘control panel’");

    let r = l.search_at("task man", 5, NOW);
    assert_eq!(r[0].target, "lugh-tasks");

    let r = l.search_at("cmd", 5, NOW);
    assert_eq!(r[0].target, "org.codeberg.dnkl.foot");
    assert_eq!(r[0].subtitle, "Matches ‘cmd’");

    let r = l.search_at("powershell", 5, NOW);
    assert_eq!(r[0].target, "org.codeberg.dnkl.foot");

    let r = l.search_at("add or remove", 5, NOW);
    assert_eq!(r[0].target, "lugh-store");

    let r = l.search_at("notepad", 5, NOW);
    assert_eq!(r[0].target, "featherpad", "non-terminal editor preferred");

    let r = l.search_at("file explorer", 5, NOW);
    assert_eq!(r[0].target, "lugh-files");

    let r = l.search_at("device manager", 5, NOW);
    let dev = r.iter().find(|r| r.kind == ResultKind::Setting).unwrap();
    assert_eq!(dev.target, "devices");
    assert_eq!(dev.group, "Settings");
    assert!(dev.subtitle.contains("Matches ‘device manager’"));

    let r = l.search_at("regedit", 5, NOW);
    let help = r.iter().find(|r| r.kind == ResultKind::File).unwrap();
    assert!(help.target.ends_with(".config/lugh/desktop.toml"));
    assert_eq!(help.group, "Files");

    assert!(
        l.search_at("cm", 5, NOW)
            .iter()
            .all(|r| !r.subtitle.starts_with("Matches")),
        "2-char prefixes do not trigger aliases"
    );
}

#[test]
fn alias_does_not_relabel_a_better_own_match() {
    let mut l = launcher();
    let r = l.search_at("files", 5, NOW);
    assert_eq!(r[0].subtitle, "File Manager");
}

#[test]
fn calculator_and_commands() {
    let mut l = launcher();
    let r = l.search_at("2+2*3", 10, NOW);
    let c = r.iter().find(|r| r.kind == ResultKind::Calc).unwrap();
    assert_eq!(
        (c.title.as_str(), c.target.as_str(), c.group.as_str()),
        ("8", "8", "Calculator")
    );

    let r = l.search_at("5 km in mi", 10, NOW);
    assert_eq!(
        r.iter().find(|r| r.kind == ResultKind::Calc).unwrap().title,
        "3.106855961 mi"
    );

    let r = l.search_at("> htop -d 5", 10, NOW);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].kind, ResultKind::Command);
    assert_eq!(r[0].target, "htop -d 5");
    assert_eq!(r[0].group, "Run");
    assert!(l.search_at(">", 10, NOW).is_empty());
}

#[test]
fn empty_and_limit() {
    let mut l = launcher();
    assert!(l.search_at("", 10, NOW).is_empty());
    assert!(l.search_at("   ", 10, NOW).is_empty());
    assert!(l.search_at("f", 0, NOW).is_empty());
    assert_eq!(l.search_at("e", 3, NOW).len(), 3);
    assert!(l.search_at("qqqqzz", 10, NOW).is_empty());
}

#[derive(Debug)]
struct Fixed(Vec<SearchResult>);
impl Provider for Fixed {
    fn search(&self, _: &Query) -> Vec<SearchResult> {
        self.0.clone()
    }
}

fn res(kind: ResultKind, group: &str, title: &str, score: i64) -> SearchResult {
    SearchResult {
        kind,
        group: group.into(),
        title: title.into(),
        subtitle: String::new(),
        icon: String::new(),
        target: title.into(),
        score,
    }
}

#[test]
fn providers_are_grouped_in_display_order() {
    let mut l = launcher();
    l.add_provider(Box::new(Fixed(vec![
        res(ResultKind::File, groups::FILES, "firefox-notes.txt", 5),
        res(ResultKind::Window, groups::WINDOWS, "Firefox — Lugh", 9),
        res(ResultKind::Setting, groups::SETTINGS, "Default browser", 1),
        res(ResultKind::Setting, groups::SETTINGS, "Firewall", 3),
    ])));
    let r = l.search_at("fire", 50, NOW);
    let g: Vec<_> = r.iter().map(|r| r.group.as_str()).collect();
    let mut sorted = g.clone();
    sorted.sort_by_key(|g| groups::rank(g));
    assert_eq!(g, sorted);
    let settings: Vec<_> = r
        .iter()
        .filter(|r| r.group == "Settings")
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(settings, ["Firewall", "Default browser"]);
}

#[test]
fn recent_apps() {
    let mut l = launcher();
    l.history.record("vlc", NOW - 10).unwrap();
    l.history.record("uninstalled-app", NOW - 5).unwrap();
    l.history.record("firefox", NOW).unwrap();
    let r = l.recent(5);
    let ids: Vec<_> = r.iter().map(|r| r.app_id.as_str()).collect();
    assert_eq!(ids, ["firefox", "vlc"]);
    assert_eq!(r[0].name, "Firefox");
    assert_eq!(r[0].icon, "firefox");
    assert_eq!(l.recent(1).len(), 1);
}
