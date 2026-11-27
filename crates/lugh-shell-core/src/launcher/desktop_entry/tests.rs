use super::*;

const FIREFOX: &str = "\
# comment
[Desktop Entry]
Version=1.5
Type=Application
Name=Firefox
Name[fr]=Firefox (fr)
Name[fr_FR]=Firefox France
Name[de]=Feuerfuchs
GenericName=Web Browser
GenericName[fr]=Navigateur Web
Comment=Browse the Web
Keywords=Internet;WWW;Browser;Web;Explorer;
Keywords[fr]=Internet;Navigateur;
Exec=/usr/lib/firefox/firefox %u
TryExec=firefox
Icon=firefox
Terminal=false
Categories=Network;WebBrowser;
MimeType=text/html;x-scheme-handler/http;
StartupWMClass=firefox
Actions=new-window;new-private-window;missing;

[Desktop Action new-private-window]
Name=New Private Window
Name[fr]=Nouvelle fenêtre privée
Exec=/usr/lib/firefox/firefox --private-window %u

[Desktop Action new-window]
Name=New Window
Exec=/usr/lib/firefox/firefox --new-window %u

[Desktop Action unlisted]
Name=Unlisted
";

#[test]
fn parses_core_keys() {
    let e = DesktopEntry::parse(FIREFOX, "firefox", &Locale::untranslated()).unwrap();
    assert_eq!(e.id, "firefox");
    assert_eq!(e.entry_type, EntryType::Application);
    assert_eq!(e.name, "Firefox");
    assert_eq!(e.untranslated_name, None);
    assert_eq!(e.generic_name.as_deref(), Some("Web Browser"));
    assert_eq!(e.comment.as_deref(), Some("Browse the Web"));
    assert_eq!(
        e.keywords,
        ["Internet", "WWW", "Browser", "Web", "Explorer"]
    );
    assert_eq!(e.exec.as_deref(), Some("/usr/lib/firefox/firefox %u"));
    assert_eq!(e.exec_program(), Some("firefox"));
    assert_eq!(e.try_exec.as_deref(), Some("firefox"));
    assert_eq!(e.icon.as_deref(), Some("firefox"));
    assert!(!e.terminal);
    assert_eq!(e.categories, ["Network", "WebBrowser"]);
    assert_eq!(e.mime_types.len(), 2);
    assert_eq!(e.startup_wm_class.as_deref(), Some("firefox"));
}

#[test]
fn actions_follow_actions_key_order() {
    let e = DesktopEntry::parse(FIREFOX, "firefox", &Locale::untranslated()).unwrap();
    let ids: Vec<_> = e.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["new-window", "new-private-window"]);
    assert_eq!(e.actions[1].name, "New Private Window");
    assert_eq!(
        e.actions[1].exec.as_deref(),
        Some("/usr/lib/firefox/firefox --private-window %u")
    );
}

#[test]
fn locale_fallback_chain() {
    let fr_fr = DesktopEntry::parse(FIREFOX, "f", &Locale::parse("fr_FR.UTF-8")).unwrap();
    assert_eq!(fr_fr.name, "Firefox France");
    assert_eq!(fr_fr.untranslated_name.as_deref(), Some("Firefox"));
    assert_eq!(fr_fr.generic_name.as_deref(), Some("Navigateur Web"));
    assert_eq!(fr_fr.keywords, ["Internet", "Navigateur"]);
    assert_eq!(fr_fr.comment.as_deref(), Some("Browse the Web"));
    assert_eq!(fr_fr.actions[1].name, "Nouvelle fenêtre privée");

    let fr_be = DesktopEntry::parse(FIREFOX, "f", &Locale::parse("fr_BE")).unwrap();
    assert_eq!(fr_be.name, "Firefox (fr)");

    let de = DesktopEntry::parse(FIREFOX, "f", &Locale::parse("de_DE@euro")).unwrap();
    assert_eq!(de.name, "Feuerfuchs");

    let rw = DesktopEntry::parse(FIREFOX, "f", &Locale::parse("rw_RW")).unwrap();
    assert_eq!(rw.name, "Firefox");
}

#[test]
fn locale_modifier_ranking() {
    let text = "[Desktop Entry]\nName=A\nName[sr@latin]=B\nName[sr_RS]=C\nName[sr]=D\n";
    let l = Locale::parse("sr_RS@latin");
    assert_eq!(DesktopEntry::parse(text, "x", &l).unwrap().name, "C");
    let text2 = "[Desktop Entry]\nName=A\nName[sr@latin]=B\nName[sr]=D\n";
    assert_eq!(DesktopEntry::parse(text2, "x", &l).unwrap().name, "B");
    assert_eq!(
        DesktopEntry::parse(text2, "x", &Locale::parse("sr"))
            .unwrap()
            .name,
        "D"
    );
    assert_eq!(Locale::parse("C"), Locale::untranslated());
    assert_eq!(Locale::parse("POSIX.UTF-8"), Locale::untranslated());
}

#[test]
fn escapes_and_lists() {
    let text = "[Desktop Entry]\nName=Tab\\tName\\sX\\\\Y\nComment=Line1\\nLine2\nKeywords=a\\;b;c ; ;d\\\\;\nExec=foo\n";
    let e = DesktopEntry::parse(text, "x", &Locale::untranslated()).unwrap();
    assert_eq!(e.name, "Tab\tName X\\Y");
    assert_eq!(e.comment.as_deref(), Some("Line1\nLine2"));
    assert_eq!(e.keywords, ["a;b", "c", "d\\"]);
    assert_eq!(split_list("one"), ["one"]);
    assert!(split_list("").is_empty());
    assert_eq!(unescape("trailing\\"), "trailing\\");
}

#[test]
fn forgiving_about_whitespace_and_junk() {
    let text = "\n  [Desktop Entry]\nName = Spaced \njunk line without equals\nNoDisplay=true\nExec=x\n[Other Group]\nName=Ignored\n";
    let e = DesktopEntry::parse(text, "x", &Locale::untranslated()).unwrap();
    assert_eq!(e.name, "Spaced");
    assert!(e.no_display);
}

#[test]
fn duplicate_keys_keep_first() {
    let text = "[Desktop Entry]\nName=First\nName=Second\nIcon=a\nIcon=b\nExec=x\n";
    let e = DesktopEntry::parse(text, "x", &Locale::untranslated()).unwrap();
    assert_eq!(e.name, "First");
    assert_eq!(e.icon.as_deref(), Some("a"));
}

#[test]
fn rejects_missing_group_or_name() {
    assert!(matches!(
        DesktopEntry::parse("Name=x\n", "x", &Locale::untranslated()),
        Err(ParseError::NoDesktopEntryGroup)
    ));
    assert!(matches!(
        DesktopEntry::parse("[Desktop Entry]\nExec=x\n", "x", &Locale::untranslated()),
        Err(ParseError::MissingName)
    ));
    assert!(matches!(
        DesktopEntry::parse("[Desktop Entry]\nName=\n", "x", &Locale::untranslated()),
        Err(ParseError::MissingName)
    ));
}

#[test]
fn visibility_rules() {
    let base = "[Desktop Entry]\nName=A\nExec=a\n";
    let desk = vec!["Lugh".to_owned(), "Hyprland".to_owned()];
    let parse = |extra: &str| {
        DesktopEntry::parse(&format!("{base}{extra}"), "a", &Locale::untranslated()).unwrap()
    };
    assert!(parse("").should_show(&desk));
    assert!(!parse("Hidden=true\n").should_show(&desk));
    assert!(!parse("NoDisplay=true\n").should_show(&desk));
    assert!(!parse("Type=Link\n").should_show(&desk));
    assert!(parse("OnlyShowIn=GNOME;Lugh;\n").should_show(&desk));
    assert!(!parse("OnlyShowIn=GNOME;KDE;\n").should_show(&desk));
    assert!(!parse("NotShowIn=hyprland;\n").should_show(&desk));
    assert!(parse("NotShowIn=KDE;\n").should_show(&desk));
    let no_exec =
        DesktopEntry::parse("[Desktop Entry]\nName=A\n", "a", &Locale::untranslated()).unwrap();
    assert!(!no_exec.should_show(&desk));
    assert!(parse("DBusActivatable=true\n").dbus_activatable);
}

#[test]
fn try_exec_checks_path() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("realprog");
    std::fs::write(&bin, "#!/bin/sh\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let dirs = vec![dir.path().to_owned()];
    let mk = |t: &str| {
        DesktopEntry::parse(
            &format!("[Desktop Entry]\nName=A\nExec=a\nTryExec={t}\n"),
            "a",
            &Locale::untranslated(),
        )
        .unwrap()
    };
    assert!(mk("realprog").try_exec_ok(&dirs));
    assert!(!mk("nosuchprog-lugh").try_exec_ok(&dirs));
    assert!(mk(bin.to_str().unwrap()).try_exec_ok(&[]));
    assert!(!mk("/nonexistent/lugh/prog").try_exec_ok(&dirs));
}

#[test]
fn exec_program_variants() {
    assert_eq!(exec_program("gimp-2.10 %U"), Some("gimp-2.10"));
    assert_eq!(
        exec_program("env FOO=1 BAR=2 /usr/bin/code --new"),
        Some("code")
    );
    assert_eq!(
        exec_program(
            "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=obs com.obsproject.Studio"
        ),
        Some("obs")
    );
    assert_eq!(
        exec_program("/usr/bin/flatpak run --branch=stable org.gnome.Maps"),
        Some("Maps")
    );
    assert_eq!(exec_program("\"/opt/My App/bin\""), Some("bin"));
    assert_eq!(exec_program(""), None);
}
