use super::*;
use crate::services::Event;

const DEVICES: &str = r#"{
    "mice": [],
    "keyboards": [
        {"address":"0x1","name":"power-button","layout":"us","active_keymap":"English (US)","capsLock":false,"main":false},
        {"address":"0x2","name":"at-translated-set-2-keyboard","rules":"","model":"","layout":"us,fr","variant":"","options":"",
         "active_keymap":"French","capsLock":true,"numLock":false,"main":true}
    ],
    "tablets": [], "touch": [], "switches": []
}"#;

#[test]
fn devices_main_keyboard_by_description() {
    assert_eq!(
        parse_devices(DEVICES),
        Some(KbState {
            layouts: vec!["us".into(), "fr".into()],
            current: "fr".into(),
            caps_lock: true,
        })
    );
}

#[test]
fn devices_index_wins_over_description() {
    let json = r#"{"keyboards":[{"layout":"us, de(nodeadkeys) ,rw","active_keymap":"Something unknown",
        "active_layout_index":2,"capsLock":false}]}"#;
    let s = parse_devices(json).unwrap_or_default();
    assert_eq!(s.layouts, ["us", "de", "rw"]);
    assert_eq!(s.current, "rw");
    // An index out of range or an unknown description: the first layout.
    let json =
        r#"{"keyboards":[{"layout":"us,fr","active_keymap":"Klingon","active_layout_index":7}]}"#;
    assert_eq!(parse_devices(json).unwrap_or_default().current, "us");
}

#[test]
fn devices_without_keyboards_or_garbage() {
    assert_eq!(parse_devices(r#"{"keyboards":[]}"#), None);
    assert_eq!(parse_devices("unknown request"), None);
    assert_eq!(parse_devices("{}"), None);
}

#[test]
fn descriptions_pick_the_most_specific_layout() {
    let l = |codes: &[&str]| codes.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        index_by_description(&l(&["us", "fr"]), "English (US)"),
        Some(0)
    );
    assert_eq!(
        index_by_description(&l(&["us", "gb"]), "English (UK)"),
        Some(1)
    );
    assert_eq!(
        index_by_description(&l(&["pt", "br"]), "Portuguese (Brazil)"),
        Some(1)
    );
    assert_eq!(
        index_by_description(&l(&["br", "pt"]), "Portuguese"),
        Some(1)
    );
    assert_eq!(index_by_description(&l(&["us", "fr"]), "Klingon"), None);
}

#[test]
fn fallback_sources() {
    assert_eq!(
        env_layouts(Some("us,fr")),
        KbState {
            layouts: vec!["us".into(), "fr".into()],
            current: "us".into(),
            caps_lock: false,
        }
    );
    assert_eq!(env_layouts(None), KbState::default());
    assert_eq!(env_layouts(Some(" , ")), KbState::default());
    let status = "System Locale: LANG=en_US.UTF-8\n    VC Keymap: us\n   X11 Layout: us,fr\n    X11 Model: pc105\n";
    assert_eq!(parse_localectl(status), ["us", "fr"]);
    assert!(parse_localectl("   X11 Layout: (unset)\n").is_empty());
    assert!(parse_localectl("   X11 Layout: n/a\n").is_empty());
    assert!(parse_localectl("nothing here").is_empty());
}

#[test]
fn patches_carry_only_changed_keys() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap_or_else(|e| panic!("runtime: {e}"));
    let (tx, rx) = std::sync::mpsc::channel();
    let inner = Arc::new(Inner {
        sink: Sink::new(move |e| {
            let _ = tx.send(e);
        }),
        runtime: rt.handle().clone(),
        hyprland: None,
        state: Mutex::new(env_layouts(Some("us,fr"))),
    });
    let svc = KeyboardService(Arc::clone(&inner));
    assert_eq!(
        svc.state(),
        json!({ "layouts": ["us", "fr"], "current": "us", "capsLock": false })
    );
    let mut s = inner.snapshot();
    s.current = "fr".into();
    inner.set(s.clone());
    assert_eq!(
        rx.try_recv().ok(),
        Some(Event::Patch {
            service: "keyboard",
            data: json!({ "current": "fr" })
                .as_object()
                .cloned()
                .unwrap_or_default(),
        })
    );
    inner.set(s);
    assert!(rx.try_recv().is_err());
    // Without Hyprland the calls are accepted and do nothing.
    assert_eq!(svc.call("next", &[]), Ok(Value::Null));
    assert_eq!(svc.call("refresh", &[]), Ok(Value::Null));
    assert!(matches!(
        svc.call("prev", &[]),
        Err(CallError::UnknownMethod(_))
    ));
    assert!(rx.try_recv().is_err());
}
