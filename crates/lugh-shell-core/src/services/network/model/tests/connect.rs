use super::*;

#[test]
fn connect_known_profile_activates_it() {
    let mut m = machine();
    // Leave "Home" first so it is not the current network.
    state(&mut m, 30, 100, 0);
    let fx = connect(&mut m, "Home", "");
    assert_eq!(
        io(&fx),
        [&Request::Activate {
            attempt: 1,
            device: DEV.to_owned(),
            profile: "/profile/1".to_owned(),
            ap: "/ap/1".to_owned(),
            psk: None,
        }]
    );
    assert!(fx.contains(&Effect::Timer(TimerKind::Connect, 1, CONNECT_TIMEOUT)));
    assert_eq!(m.view().connecting_ssid, "Home");
    state(&mut m, 50, 40, 0);
    assert!(state(&mut m, 100, 90, 0).is_empty());
    let v = m.view();
    assert_eq!((v.connecting_ssid.as_str(), v.ssid.as_str()), ("", "Home"));
    // The timer of a finished attempt changes nothing.
    assert!(m.handle(Input::Timeout(TimerKind::Connect, 1)).is_empty());
    assert_eq!(m.view().last_error, "");
}

#[test]
fn connect_new_network_then_success_keeps_the_profile() {
    let mut m = machine();
    let fx = connect(&mut m, "Office", "s3cret");
    assert_eq!(
        io(&fx),
        [&Request::AddAndActivate {
            attempt: 1,
            device: DEV.to_owned(),
            ap: "/ap/4".to_owned(),
            ssid: "Office".to_owned(),
            security: Security::Psk,
            psk: "s3cret".to_owned(),
        }]
    );
    state(&mut m, 40, 30, 0);
    m.handle(Input::ActiveAp(Some("/ap/4".to_owned())));
    assert_eq!(m.view().connecting_ssid, "Office");
    state(&mut m, 100, 90, 0);
    // The reply to AddAndActivate may come after the device is up.
    let fx = m.handle(Input::ProfileCreated {
        attempt: 1,
        path: "/profile/9".to_owned(),
    });
    assert!(fx.is_empty());
    let v = m.view();
    assert_eq!(
        (v.ssid.as_str(), v.connecting_ssid.as_str()),
        ("Office", "")
    );
    assert!(v.networks[0].connected && v.networks[0].ssid == "Office");
}

#[test]
fn open_network_gets_no_password() {
    let mut m = machine();
    let fx = connect(&mut m, "Cafe", "ignored");
    assert!(matches!(
        io(&fx)[..],
        [Request::AddAndActivate { security: Security::Open, psk, .. }] if psk.is_empty()
    ));
}

#[test]
fn wrong_password_fails_cleans_up_and_explains() {
    let mut m = machine();
    connect(&mut m, "Office", "wrong");
    m.handle(Input::ProfileCreated {
        attempt: 1,
        path: "/profile/9".to_owned(),
    });
    state(&mut m, 40, 30, 0);
    state(&mut m, 50, 40, 0);
    // need-auth after config: rejected handshake.
    let fx = state(&mut m, 60, 50, 0);
    assert_eq!(
        io(&fx),
        [
            &Request::Disconnect {
                device: DEV.to_owned()
            },
            &Request::DeleteProfile("/profile/9".to_owned()),
        ]
    );
    let v = m.view();
    assert_eq!(v.last_error, "Couldn't connect to Office. Wrong password?");
    assert_eq!(v.connecting_ssid, "");
    // The follow-up failed state does not repeat the cleanup.
    assert!(state(&mut m, 120, 60, 7).is_empty());
}

#[test]
fn failed_state_reasons_and_late_profile() {
    let mut m = machine();
    connect(&mut m, "Office", "pw");
    let fx = state(&mut m, 120, 50, 7);
    assert!(io(&fx).is_empty());
    assert_eq!(
        m.view().last_error,
        "Couldn't connect to Office. Wrong password?"
    );
    // The profile path arrives after the failure: still removed.
    let fx = m.handle(Input::ProfileCreated {
        attempt: 1,
        path: "/profile/9".to_owned(),
    });
    assert_eq!(io(&fx), [&Request::DeleteProfile("/profile/9".to_owned())]);

    connect(&mut m, "Cafe", "");
    assert_eq!(m.view().last_error, "", "a new attempt clears the error");
    state(&mut m, 120, 50, 53);
    assert_eq!(
        m.view().last_error,
        "Couldn't connect to Cafe. It's out of range."
    );
}

#[test]
fn connect_timeout_and_refused_request() {
    let mut m = machine();
    connect(&mut m, "Office", "pw");
    state(&mut m, 50, 40, 0);
    assert!(m.handle(Input::Timeout(TimerKind::Connect, 99)).is_empty());
    let fx = m.handle(Input::Timeout(TimerKind::Connect, 1));
    assert_eq!(
        io(&fx),
        [&Request::Disconnect {
            device: DEV.to_owned()
        }]
    );
    assert_eq!(
        m.view().last_error,
        "Couldn't connect to Office. Wrong password?"
    );

    connect(&mut m, "Cafe", "");
    m.handle(Input::ActivateFailed { attempt: 1 });
    assert_eq!(m.view().connecting_ssid, "Cafe", "stale id is ignored");
    m.handle(Input::ActivateFailed { attempt: 2 });
    let v = m.view();
    assert_eq!(v.connecting_ssid, "");
    assert_eq!(v.last_error, "Couldn't connect to Cafe.");
}

#[test]
fn connect_refused_without_touching_the_system() {
    let mut m = machine();
    assert!(connect(&mut m, "Nowhere", "pw").is_empty());
    assert_eq!(
        m.view().last_error,
        "Couldn't connect to Nowhere. It's out of range."
    );
    assert!(connect(&mut m, "Office", "").is_empty());
    assert_eq!(
        m.view().last_error,
        "Couldn't connect to Office. Wrong password?"
    );
    m.handle(Input::ApUpsert(
        "/ap/7".to_owned(),
        ap("Campus", 60, SEC_KEY_MGMT_8021X),
    ));
    assert!(connect(&mut m, "Campus", "pw").is_empty());
    assert!(
        m.view()
            .last_error
            .starts_with("Couldn't connect to Campus.")
    );
    // Already on it: nothing to do, and the old error goes away.
    assert!(connect(&mut m, "Home", "").is_empty());
    assert_eq!(m.view().last_error, "");
    assert_eq!(m.view().connecting_ssid, "");
}

#[test]
fn known_profile_with_new_password_updates_it() {
    let mut m = machine();
    m.handle(Input::Known(HashMap::from([(
        "Office".to_owned(),
        "/profile/2".to_owned(),
    )])));
    let fx = connect(&mut m, "Office", "new-pw");
    assert!(matches!(
        io(&fx)[..],
        [Request::Activate { profile, psk: Some(p), .. }] if profile == "/profile/2" && p == "new-pw"
    ));
    // A failing saved profile is never deleted.
    let fx = state(&mut m, 120, 50, 7);
    assert!(io(&fx).is_empty());
}

#[test]
fn replacing_an_attempt_removes_its_profile() {
    let mut m = machine();
    connect(&mut m, "Office", "pw");
    m.handle(Input::ProfileCreated {
        attempt: 1,
        path: "/profile/9".to_owned(),
    });
    let fx = connect(&mut m, "Cafe", "");
    assert_eq!(io(&fx)[0], &Request::DeleteProfile("/profile/9".to_owned()));
    assert_eq!(m.view().connecting_ssid, "Cafe");
    assert_eq!(m.view().last_error, "");
}
