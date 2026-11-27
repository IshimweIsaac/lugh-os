use super::scope::scope_unit_name_with;
use super::*;
use std::sync::{Arc, Mutex};

fn argv(exec: &str) -> Vec<String> {
    exec_to_argv(exec, &[], &[], None, "App", None).unwrap()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn plain_and_quoted() {
    assert_eq!(argv("firefox"), s(&["firefox"]));
    assert_eq!(argv("  foot   -e  htop "), s(&["foot", "-e", "htop"]));
    assert_eq!(
        argv(r#""/opt/My App/bin/app" --name "a \"b\" \$c \\ \`d\`""#),
        s(&["/opt/My App/bin/app", "--name", r#"a "b" $c \ `d`"#])
    );
    assert_eq!(argv(r#"app --title="x y""#), s(&["app", "--title=x y"]));
    assert_eq!(argv(r#"app """#), s(&["app", ""]));
    assert_eq!(argv(r"app a\ b"), s(&["app", "a b"]));
    assert_eq!(argv(r#"sh -c "echo \q""#), s(&["sh", "-c", r"echo \q"]));
}

#[test]
fn exec_errors() {
    assert!(matches!(
        exec_to_argv(r#"app "unterminated"#, &[], &[], None, "", None),
        Err(LaunchError::InvalidExec { .. })
    ));
    assert!(matches!(
        exec_to_argv("   ", &[], &[], None, "", None),
        Err(LaunchError::EmptyCommand)
    ));
    assert!(matches!(
        exec_to_argv("%U", &[], &[], None, "", None),
        Err(LaunchError::EmptyCommand)
    ));
}

#[test]
fn field_codes() {
    let files = s(&["/home/a/My File.pdf", "/tmp/b.txt"]);
    let urls = s(&["https://lugh.example/x", "file:///home/a/c%20d.png"]);
    let desktop = Path::new("/usr/share/applications/app.desktop");
    let run = |exec: &str| {
        exec_to_argv(
            exec,
            &files,
            &urls,
            Some("app-icon"),
            "My App",
            Some(desktop),
        )
        .unwrap()
    };
    assert_eq!(
        run("app %F"),
        s(&[
            "app",
            "/home/a/My File.pdf",
            "/tmp/b.txt",
            "/home/a/c d.png"
        ])
    );
    assert_eq!(run("app %f"), s(&["app", "/home/a/My File.pdf"]));
    assert_eq!(
        run("app %U"),
        s(&[
            "app",
            "https://lugh.example/x",
            "file:///home/a/c%20d.png",
            "/home/a/My File.pdf",
            "/tmp/b.txt"
        ])
    );
    assert_eq!(
        run("app --url=%u"),
        s(&["app", "--url=https://lugh.example/x"])
    );
    assert_eq!(
        run("app %i %c %k"),
        s(&[
            "app",
            "--icon",
            "app-icon",
            "My App",
            "/usr/share/applications/app.desktop"
        ])
    );
    assert_eq!(run("app 100%% %d %D %n %N %v %m"), s(&["app", "100%"]));
    assert_eq!(run(r#"app "%c""#), s(&["app", "My App"]));
    assert_eq!(run("app %x"), s(&["app"]));
    assert_eq!(run("app 50%"), s(&["app", "50%"]));
}

#[test]
fn missing_values_drop_arguments() {
    assert_eq!(argv("app %f %F %u %U %i"), s(&["app"]));
    assert_eq!(argv("app --file=%f"), s(&["app", "--file="]));
    assert_eq!(argv(r#"app "%f""#), s(&["app", ""]));
    assert_eq!(
        exec_to_argv("app %i", &[], &[], Some(""), "", None).unwrap(),
        s(&["app"])
    );
}

#[test]
fn file_urls() {
    assert_eq!(file_url_to_path("file:///a/b%2Fc"), Some("/a/b/c".into()));
    assert_eq!(
        file_url_to_path("file://localhost/x%20y"),
        Some("/x y".into())
    );
    assert_eq!(file_url_to_path("file:///bad%zz%"), Some("/bad%zz%".into()));
    assert_eq!(file_url_to_path("file:///end%4"), Some("/end%4".into()));
    assert_eq!(file_url_to_path("file://server/share"), None);
    assert_eq!(file_url_to_path("https://x/y"), None);
}

#[test]
fn unit_names() {
    assert_eq!(
        scope_unit_name_with("firefox", "0123456789abcdef"),
        "app-lugh-firefox-0123456789abcdef.scope"
    );
    assert_eq!(
        scope_unit_name_with("org.codeberg.dnkl.foot", "ab"),
        "app-lugh-org.codeberg.dnkl.foot-ab.scope"
    );
    assert_eq!(
        scope_unit_name_with("lugh-files", "ab"),
        r"app-lugh-lugh\x2dfiles-ab.scope"
    );
    assert_eq!(
        scope_unit_name_with(".hidden app/é", "ab"),
        r"app-lugh-\x2ehidden\x20app-\xc3\xa9-ab.scope"
    );
    assert_eq!(
        scope_unit_name_with("  ", "ab"),
        "app-lugh-unknown-ab.scope"
    );

    let long = scope_unit_name(&"-".repeat(500));
    assert!(long.len() <= UNIT_NAME_MAX, "{}", long.len());
    assert!(long.starts_with(SCOPE_PREFIX) && long.ends_with(".scope"));
    let middle = &long[SCOPE_PREFIX.len()..long.len() - ".scope".len() - 17];
    assert!(middle.len().is_multiple_of(4), "no escape sequence is cut");

    let a = scope_unit_name("firefox");
    let b = scope_unit_name("firefox");
    assert_ne!(a, b);
    assert_eq!(a.len(), "app-lugh-firefox-".len() + 16 + ".scope".len());
    assert!(a.is_ascii());
}

#[test]
fn terminals() {
    let cmd = s(&["htop"]);
    let have = |names: &'static [&'static str]| {
        move |p: &str| names.contains(&p).then(|| PathBuf::from(p))
    };
    assert_eq!(
        terminal_argv(
            &cmd,
            Some("alacritty --class x"),
            have(&["alacritty", "foot"])
        )
        .unwrap(),
        s(&["alacritty", "--class", "x", "-e", "htop"])
    );
    assert_eq!(
        terminal_argv(&cmd, Some("missing-term"), have(&["foot"])).unwrap(),
        s(&["foot", "htop"])
    );
    assert_eq!(
        terminal_argv(&cmd, None, have(&["x-terminal-emulator"])).unwrap(),
        s(&["x-terminal-emulator", "-e", "htop"])
    );
    assert_eq!(
        terminal_argv(&cmd, Some(""), have(&["foot"])).unwrap(),
        s(&["foot", "htop"])
    );
    assert!(matches!(
        terminal_argv(&cmd, None, have(&[])),
        Err(LaunchError::NoTerminal)
    ));
}

#[test]
fn find_program_on_path() {
    assert!(find_program("sh").is_some());
    assert!(find_program("/bin/sh").is_some());
    assert!(find_program("definitely-not-a-program-lugh").is_none());
    assert!(find_program("/etc/hostname-not-exec-lugh").is_none());
}

#[derive(Debug, Default)]
struct Recorder {
    calls: Mutex<Vec<(String, u32, String)>>,
    fail: bool,
}

impl ScopeManager for Arc<Recorder> {
    fn start_scope(&self, unit: &str, pid: u32, description: &str) -> Result<(), ScopeError> {
        self.calls
            .lock()
            .unwrap()
            .push((unit.to_owned(), pid, description.to_owned()));
        if self.fail {
            Err(ScopeError::Bus(zbus::Error::Failure("no bus".into())))
        } else {
            Ok(())
        }
    }
}

#[test]
fn launch_moves_the_process_into_a_scope() {
    let rec = Arc::new(Recorder::default());
    let launcher = AppLauncher::with_scopes(Arc::clone(&rec));
    let mut req = LaunchRequest::new("lugh-files", s(&["sh", "-c", "exit 0"]));
    req.description = Some("Files".into());
    req.env.push(("LUGH_TEST".into(), "1".into()));
    req.working_dir = Some(std::env::temp_dir());
    let h = launcher.launch(&req).unwrap();
    assert!(h.scoped);
    assert!(h.unit.starts_with(r"app-lugh-lugh\x2dfiles-"));
    let calls = rec.calls.lock().unwrap();
    assert_eq!(
        calls.as_slice(),
        [(h.unit.clone(), h.pid, "Files".to_owned())]
    );
}

#[test]
fn launch_survives_scope_failure() {
    let rec = Arc::new(Recorder {
        fail: true,
        ..Recorder::default()
    });
    let launcher = AppLauncher::with_scopes(Arc::clone(&rec));
    let mut req = LaunchRequest::new("true", s(&["true"]));
    req.working_dir = Some("/nonexistent/lugh".into());
    let h = launcher.launch(&req).unwrap();
    assert!(!h.scoped);
    assert!(h.pid > 0);
}

#[test]
fn launch_errors() {
    let launcher = AppLauncher::with_scopes(NoScopes);
    assert!(matches!(
        launcher.launch(&LaunchRequest::new("x", vec![])),
        Err(LaunchError::EmptyCommand)
    ));
    assert!(matches!(
        launcher.launch(&LaunchRequest::new("x", s(&["/nonexistent/lugh-app"]))),
        Err(LaunchError::Spawn { .. })
    ));
}
