use super::*;

fn note(summary: &str) -> Incoming {
    Incoming {
        app_name: "Firefox".into(),
        app_icon: "firefox".into(),
        summary: summary.into(),
        urgency: 1,
        banners: true,
        ..Incoming::default()
    }
}

fn ids(v: &Value) -> Vec<u64> {
    v.as_array()
        .map(|a| a.iter().filter_map(|n| n["nid"].as_u64()).collect())
        .unwrap_or_default()
}

#[test]
fn insert_is_newest_first_with_mock_types() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let mut a = note("one");
    a.actions = vec![("default".into(), "Open".into())];
    assert_eq!(s.insert(a, 1000, &mut fx), 1);
    assert_eq!(s.insert(note("two"), 2000, &mut fx), 2);
    assert!(fx.popups && fx.history && fx.closed.is_empty());
    assert_eq!(ids(&s.popups_json()), [2, 1]);
    assert_eq!(ids(&s.history_json()), [2, 1]);
    let row = &s.history_json()[1];
    assert_eq!(
        *row,
        json!({ "nid": 1, "appName": "Firefox", "appIcon": "firefox", "summary": "one",
                "body": "", "urgency": 1, "time": 1000,
                "actions": "[{\"key\":\"default\",\"label\":\"Open\"}]", "image": "" })
    );
    assert!(row["nid"].is_u64() && row["time"].is_u64() && row["actions"].is_string());
}

#[test]
fn replace_updates_in_place_and_pops_again() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let a = s.insert(note("a"), 1, &mut fx);
    s.insert(note("b"), 2, &mut fx);
    s.expire(a, &mut fx);
    assert_eq!(ids(&s.popups_json()), [2]);
    assert!(fx.closed.is_empty(), "still open in the history");

    let mut fx = Effects::default();
    let mut r = note("a2");
    r.replaces_id = a;
    assert_eq!(s.insert(r, 3, &mut fx), a);
    assert_eq!(ids(&s.popups_json()), [1, 2], "popped again, newest first");
    assert_eq!(ids(&s.history_json()), [2, 1], "history row kept its place");
    assert_eq!(s.history_json()[1]["summary"], "a2");
    assert_eq!(s.history_json()[1]["time"], 3);

    // Replacing a visible toast keeps its position.
    let mut r = note("b2");
    r.replaces_id = 2;
    s.insert(r, 4, &mut fx);
    assert_eq!(ids(&s.popups_json()), [1, 2]);
    assert_eq!(s.popups_json()[1]["summary"], "b2");
    assert!(fx.closed.is_empty());

    // An unknown replaces_id keeps the requested id; new ids skip it.
    let mut r = note("c");
    r.replaces_id = 3;
    assert_eq!(s.insert(r, 5, &mut fx), 3);
    assert_eq!(s.insert(note("d"), 6, &mut fx), 4);
}

#[test]
fn expire_dismiss_close_reasons() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let a = s.insert(note("a"), 1, &mut fx);
    let b = s.insert(note("b"), 2, &mut fx);
    let c = s.insert(note("c"), 3, &mut fx);

    let mut fx = Effects::default();
    s.expire(a, &mut fx);
    assert_eq!(
        fx,
        Effects {
            popups: true,
            history: false,
            closed: vec![]
        }
    );
    s.expire(a, &mut fx);
    s.expire(99, &mut fx);
    assert!(!fx.history && fx.closed.is_empty());

    let mut fx = Effects::default();
    s.remove(a, REASON_DISMISSED, &mut fx);
    assert_eq!(
        fx,
        Effects {
            popups: false,
            history: true,
            closed: vec![(a, 2)]
        }
    );
    let mut fx = Effects::default();
    s.remove(b, REASON_CLOSED, &mut fx);
    assert_eq!(fx.closed, [(b, 3)]);
    assert!(fx.popups && fx.history);
    let mut fx = Effects::default();
    s.remove(b, REASON_CLOSED, &mut fx);
    assert_eq!(fx, Effects::default(), "unknown id changes nothing");

    let mut fx = Effects::default();
    s.clear_all(&mut fx);
    assert_eq!(fx.closed, [(c, 2)]);
    assert_eq!(ids(&s.popups_json()), [] as [u64; 0]);
    let mut fx = Effects::default();
    s.clear_all(&mut fx);
    assert_eq!(fx, Effects::default());
}

#[test]
fn transient_is_popup_only() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let mut t = note("t");
    t.transient = true;
    let id = s.insert(t.clone(), 1, &mut fx);
    assert!(fx.popups && !fx.history);
    assert_eq!(ids(&s.history_json()), [] as [u64; 0]);
    s.expire(id, &mut fx);
    assert_eq!(fx.closed, [(id, REASON_EXPIRED)]);

    // Under DND a transient notification is never shown: closed at once.
    s.set_dnd(true);
    let mut fx = Effects::default();
    let id = s.insert(t, 2, &mut fx);
    assert_eq!(
        fx,
        Effects {
            popups: false,
            history: false,
            closed: vec![(id, 1)]
        }
    );
}

#[test]
fn dnd_and_banners_gate_the_popup() {
    let mut s = Store::new(true);
    assert!(s.dnd() && !s.set_dnd(true));
    let mut fx = Effects::default();
    s.insert(note("quiet"), 1, &mut fx);
    assert!(!fx.popups && fx.history);
    let mut crit = note("battery");
    crit.urgency = 2;
    let c = s.insert(crit, 2, &mut fx);
    assert_eq!(ids(&s.popups_json()), [u64::from(c)]);
    assert_eq!(ids(&s.history_json()), [2, 1]);

    assert!(s.set_dnd(false));
    let mut off = note("no banner");
    off.banners = false;
    off.urgency = 2;
    s.insert(off, 3, &mut fx);
    assert_eq!(ids(&s.popups_json()), [2]);
    assert_eq!(ids(&s.history_json()), [3, 2, 1]);
}

#[test]
fn history_cap_drops_oldest() {
    let mut s = Store::new(true); // DND: no toasts, so a dropped row is closed
    let mut fx = Effects::default();
    for i in 0..HISTORY_CAP + 5 {
        s.insert(note("n"), i as u64, &mut fx);
    }
    let h = ids(&s.history_json());
    assert_eq!(h.len(), HISTORY_CAP);
    assert_eq!(h[0], (HISTORY_CAP + 5) as u64);
    assert_eq!(h[HISTORY_CAP - 1], 6);
    assert_eq!(fx.closed, [(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);

    let mut s = Store::new(false);
    let mut fx = Effects::default();
    for i in 0..POPUP_CAP + 3 {
        s.insert(note("n"), i as u64, &mut fx);
    }
    assert_eq!(ids(&s.popups_json()).len(), POPUP_CAP);
    assert!(fx.closed.is_empty(), "rows pushed off the toasts stay open");
}

#[test]
fn action_dismisses_unless_resident() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let a = s.insert(note("a"), 1, &mut fx);
    let mut r = note("r");
    r.resident = true;
    let r = s.insert(r, 2, &mut fx);

    let mut fx = Effects::default();
    assert!(s.action_invoked(a, &mut fx));
    assert_eq!(fx.closed, [(a, REASON_DISMISSED)]);
    assert!(!s.action_invoked(a, &mut fx));

    let mut fx = Effects::default();
    assert!(s.action_invoked(r, &mut fx));
    assert!(fx.popups && !fx.history && fx.closed.is_empty());
    assert_eq!(ids(&s.history_json()), [u64::from(r)]);
    assert!(
        s.action_invoked(r, &mut fx),
        "still there for a second action"
    );
}

#[test]
fn sanitizes_text() {
    assert_eq!(clean_line("  a\u{7}b\n\tc  d ", 200), "a b c d");
    assert_eq!(clean_line(&"é".repeat(300), 200).chars().count(), 200);
    assert_eq!(clean_line("ab   cd", 3), "ab");
    assert_eq!(
        clean_text(" line1\r\nline\u{1b}[0m2\tx ", 2000),
        "line1\nline[0m2 x"
    );
    assert_eq!(clean_text(&"x".repeat(3000), 2000).len(), 2000);

    let mut s = Store::new(false);
    let mut fx = Effects::default();
    let mut n = note(&"s".repeat(500));
    n.body = "b".repeat(5000);
    n.urgency = 9;
    n.actions = (0..20).map(|i| (format!("k{i}"), "L\n".into())).collect();
    n.actions.push((String::new(), "skipped".into()));
    s.insert(n, 1, &mut fx);
    let row = &s.popups_json()[0];
    assert_eq!(row["summary"].as_str().map(str::len), Some(200));
    assert_eq!(row["body"].as_str().map(str::len), Some(2000));
    assert_eq!(row["urgency"], 2);
    let acts: Value =
        serde_json::from_str(row["actions"].as_str().unwrap_or_default()).unwrap_or_default();
    assert_eq!(acts.as_array().map(Vec::len), Some(ACTIONS_MAX));
    assert_eq!(acts[0], json!({ "key": "k0", "label": "L" }));
}

#[test]
fn ids_wrap_inside_the_qml_int_range() {
    let mut s = Store::new(false);
    let mut fx = Effects::default();
    s.insert(note("first"), 1, &mut fx);
    s.last_id = i32::MAX as u32;
    assert_eq!(s.insert(note("wrapped"), 2, &mut fx), 2, "1 is still open");
    let mut big = note("big");
    big.replaces_id = u32::MAX;
    assert_eq!(s.insert(big, 3, &mut fx), 3);
}
