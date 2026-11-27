use std::io::Cursor;

use super::login::MAX_INFO_MESSAGES;
use super::*;

/// Small deterministic PRNG (xorshift64*), enough for fuzz-ish tests.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let len = usize::try_from(self.next()).unwrap_or(0) % (max + 1);
        (0..len).map(|_| self.next().to_le_bytes()[0]).collect()
    }
}

#[test]
fn requests_serialize_like_greetd_expects() {
    let json = |r: &Request| serde_json::to_string(r).unwrap();
    assert_eq!(
        json(&Request::CreateSession {
            username: "amara".into()
        }),
        r#"{"type":"create_session","username":"amara"}"#
    );
    assert_eq!(
        json(&Request::PostAuthMessageResponse {
            response: Some("pw".into())
        }),
        r#"{"type":"post_auth_message_response","response":"pw"}"#
    );
    assert_eq!(
        json(&Request::PostAuthMessageResponse { response: None }),
        r#"{"type":"post_auth_message_response"}"#
    );
    assert_eq!(
        json(&Request::StartSession {
            cmd: vec!["lugh-session".into()],
            env: vec!["A=b".into()]
        }),
        r#"{"type":"start_session","cmd":["lugh-session"],"env":["A=b"]}"#
    );
    assert_eq!(
        json(&Request::CancelSession),
        r#"{"type":"cancel_session"}"#
    );
}

#[test]
fn responses_parse() {
    assert_eq!(
        decode_response(br#"{"type":"success"}"#).unwrap(),
        Response::Success
    );
    assert_eq!(
        decode_response(
            br#"{"type":"error","error_type":"auth_error","description":"pam says no"}"#
        )
        .unwrap(),
        Response::Error {
            error_type: ErrorType::AuthError,
            description: "pam says no".into()
        }
    );
    for (name, kind) in [
        ("visible", AuthMessageType::Visible),
        ("secret", AuthMessageType::Secret),
        ("info", AuthMessageType::Info),
        ("error", AuthMessageType::Error),
    ] {
        let text =
            format!(r#"{{"type":"auth_message","auth_message_type":"{name}","auth_message":"m"}}"#);
        assert_eq!(
            decode_response(text.as_bytes()).unwrap(),
            Response::AuthMessage {
                auth_message_type: kind,
                auth_message: "m".into()
            }
        );
    }
    assert!(decode_response(br#"{"type":"nope"}"#).is_err());
    assert!(decode_response(b"").is_err());
}

#[test]
fn debug_never_shows_the_answer() {
    let text = format!(
        "{:?}",
        Request::PostAuthMessageResponse {
            response: Some("hunter2".into())
        }
    );
    assert!(!text.contains("hunter2"), "{text}");
}

#[test]
fn frame_round_trip_and_limits() {
    let frame = encode_frame(b"{}").unwrap();
    assert_eq!(decode_frame(&frame).unwrap(), Some((&b"{}"[..], 6)));
    for cut in 0..frame.len() {
        assert_eq!(decode_frame(&frame[..cut]).unwrap(), None);
    }
    assert!(matches!(
        encode_frame(&vec![0; MAX_FRAME_LEN + 1]),
        Err(IpcError::FrameTooLarge(_))
    ));
    let huge = u32::MAX.to_ne_bytes();
    assert!(matches!(
        decode_frame(&huge),
        Err(IpcError::FrameTooLarge(_))
    ));
    assert!(matches!(
        read_frame(&mut Cursor::new(huge.to_vec())),
        Err(IpcError::FrameTooLarge(_))
    ));
}

/// A reader that hands out one byte per call.
struct Trickle(Cursor<Vec<u8>>);
impl Read for Trickle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(1);
        self.0.read(&mut buf[..n])
    }
}

#[test]
fn read_frame_survives_short_reads_and_truncation() {
    let frame = encode_frame(br#"{"type":"success"}"#).unwrap();
    let mut trickle = Trickle(Cursor::new(frame.clone()));
    let payload = read_frame(&mut trickle).unwrap();
    assert_eq!(decode_response(&payload).unwrap(), Response::Success);
    for cut in 0..frame.len() {
        let err = read_frame(&mut Cursor::new(frame[..cut].to_vec())).unwrap_err();
        assert!(matches!(err, IpcError::Closed), "cut {cut}: {err}");
    }
}

#[test]
fn random_input_never_panics() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let bytes = rng.bytes(96);
        let _ = decode_response(&bytes);
        let _ = decode_request(&bytes);
        if let Ok(Some((payload, used))) = decode_frame(&bytes) {
            assert!(used <= bytes.len());
            let _ = decode_response(payload);
        }
        if let Ok(payload) = read_frame(&mut Cursor::new(bytes)) {
            let _ = decode_response(&payload);
        }
    }
}

#[test]
fn mutated_valid_messages_never_panic() {
    let mut rng = Rng(42);
    let seeds: [&[u8]; 3] = [
        br#"{"type":"success"}"#,
        br#"{"type":"error","error_type":"auth_error","description":"no"}"#,
        br#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password:"}"#,
    ];
    for round in 0..20_000_usize {
        let mut frame = encode_frame(seeds[round % seeds.len()]).unwrap();
        let flips = 1 + usize::try_from(rng.next() % 4).unwrap();
        for _ in 0..flips {
            let at = usize::try_from(rng.next()).unwrap_or(0) % frame.len();
            frame[at] = rng.next().to_le_bytes()[0];
        }
        let cut = usize::try_from(rng.next()).unwrap_or(0) % (frame.len() + 1);
        if rng.next().is_multiple_of(3) {
            frame.truncate(cut);
        }
        let mut client = Client::new(ReadOnly(Cursor::new(frame)));
        let _ = client.request(&Request::CancelSession);
    }
}

/// Reads from the cursor, swallows writes.
struct ReadOnly(Cursor<Vec<u8>>);
impl Read for ReadOnly {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}
impl Write for ReadOnly {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn scripted(responses: &[&str]) -> Login<ReadOnly> {
    let mut bytes = Vec::new();
    for r in responses {
        bytes.extend(encode_frame(r.as_bytes()).unwrap());
    }
    Login::new(Client::new(ReadOnly(Cursor::new(bytes))))
}

#[test]
fn state_machine_rejects_out_of_order_calls() {
    let mut login = scripted(&[]);
    let mut none = |_: Notice| {};
    assert!(matches!(
        login.respond(Zeroizing::new("x".into()), &mut none),
        Err(IpcError::State(_))
    ));
    assert!(matches!(
        login.start_session(vec!["x".into()], vec![]),
        Err(IpcError::State(_))
    ));
    login.cancel().unwrap(); // nothing open: no request sent
}

#[test]
fn state_machine_happy_path_with_notices() {
    let mut login = scripted(&[
        r#"{"type":"auth_message","auth_message_type":"info","auth_message":"hi"}"#,
        r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password:"}"#,
        r#"{"type":"success"}"#,
        r#"{"type":"success"}"#,
    ]);
    let mut notices = Vec::new();
    let step = login
        .create_session("amara", &mut |n| notices.push(n))
        .unwrap();
    assert_eq!(
        step,
        Step::Prompt {
            secret: true,
            text: "Password:".into()
        }
    );
    assert_eq!(
        notices,
        [Notice {
            error: false,
            text: "hi".into()
        }]
    );
    let step = login
        .respond(Zeroizing::new("pw".into()), &mut |_| {})
        .unwrap();
    assert_eq!(step, Step::Authenticated);
    assert!(login.is_authenticated());
    login
        .start_session(vec!["lugh-session".into()], vec![])
        .unwrap();
    assert!(!login.is_open());
    assert!(matches!(
        login.create_session("amara", &mut |_| {}),
        Err(IpcError::State(_))
    ));
}

#[test]
fn endless_info_messages_are_cut_off() {
    let info = r#"{"type":"auth_message","auth_message_type":"info","auth_message":"x"}"#;
    let many: Vec<&str> = std::iter::repeat_n(info, MAX_INFO_MESSAGES + 2)
        .chain([r#"{"type":"success"}"#])
        .collect();
    let mut login = scripted(&many);
    let err = login.create_session("amara", &mut |_| {}).unwrap_err();
    assert!(matches!(err, IpcError::Protocol(_)), "{err}");
    assert!(!login.is_open());
}
