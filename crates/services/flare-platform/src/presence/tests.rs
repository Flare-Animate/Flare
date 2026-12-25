//! The presence's pure parts: framing, what is sent, the throttle, the client id and where
//! Discord is looked for. The socket conversations are in `tests_socket.rs`.

#![allow(clippy::expect_used)]

#[cfg(unix)]
use std::ffi::OsString;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::activity::{self, PresenceState};
use super::frame::{self, Frame, FrameError, MAX_FRAME_BYTES, OP_FRAME};
#[cfg(unix)]
use super::socket;
use super::throttle::{MIN_UPDATE_GAP, Throttle};
use super::{Presence, PresenceError, configured_client_id, is_valid_client_id};

#[test]
fn a_frame_round_trips_with_its_opcode_and_length_little_endian() {
    let json = json!({"cmd": "SET_ACTIVITY", "nonce": "7"});
    let bytes = frame::encode(OP_FRAME, &json).expect("encodes");
    assert_eq!(&bytes[..4], &1u32.to_le_bytes());
    let body_len = bytes.len() - 8;
    assert_eq!(&bytes[4..8], &(body_len as u32).to_le_bytes());
    let back = frame::read(&mut Cursor::new(bytes)).expect("reads back");
    assert_eq!(back, Frame { op: OP_FRAME, json });
}

#[test]
fn a_frame_longer_than_the_bound_is_refused_before_its_payload_is_read() {
    // Only the header is here: a reader that trusted the length would fail on the missing body
    // instead of refusing the length.
    let mut header = Vec::new();
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&((MAX_FRAME_BYTES as u32) + 1).to_le_bytes());
    let error = frame::read(&mut Cursor::new(header)).expect_err("refused");
    assert!(matches!(error, FrameError::TooLarge(n) if n == MAX_FRAME_BYTES + 1));
}

#[test]
fn an_outgoing_frame_over_the_bound_is_not_encoded() {
    let big = "x".repeat(MAX_FRAME_BYTES);
    let error = frame::encode(OP_FRAME, &json!({ "s": big })).expect_err("too large");
    assert!(matches!(error, FrameError::TooLarge(_)));
}

#[test]
fn a_garbled_payload_is_rejected_as_not_json() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&5u32.to_le_bytes());
    bytes.extend_from_slice(b"{oops");
    let error = frame::read(&mut Cursor::new(bytes)).expect_err("garbled");
    assert!(matches!(error, FrameError::NotJson));
}

#[test]
fn a_frame_cut_short_is_an_io_error_not_a_frame() {
    let mut bytes = frame::encode(OP_FRAME, &json!({"a": 1})).expect("encodes");
    bytes.truncate(bytes.len() - 2);
    let error = frame::read(&mut Cursor::new(bytes)).expect_err("truncated");
    assert!(matches!(error, FrameError::Io(_)));
}

#[test]
fn the_handshake_and_activity_have_the_shape_discord_reads() {
    let handshake = activity::handshake("1234");
    assert_eq!(handshake, json!({"v": 1, "client_id": "1234"}));

    let set = activity::set_activity(9, 42, PresenceState::Drawing, 1_700_000_000);
    assert_eq!(set["cmd"], "SET_ACTIVITY");
    assert_eq!(set["nonce"], "9");
    assert_eq!(set["args"]["pid"], 42);
    let shown = &set["args"]["activity"];
    assert_eq!(shown["details"], "Animating in Flare");
    assert_eq!(shown["state"], "Drawing");
    assert_eq!(shown["timestamps"]["start"], 1_700_000_000u64);
    assert_eq!(shown["assets"]["large_image"], "flare");

    let clear = activity::clear_activity(10, 42);
    assert_eq!(clear["args"]["activity"], Value::Null);
    assert_eq!(clear["nonce"], "10");
}

#[test]
fn the_activity_carries_only_fixed_words_never_a_path_a_name_or_a_user() {
    let allowed = [
        "SET_ACTIVITY",
        "Animating in Flare",
        "Drawing",
        "Editing the timeline",
        "Idle",
        "flare",
    ];
    for state in [
        PresenceState::Drawing,
        PresenceState::EditingTimeline,
        PresenceState::Idle,
    ] {
        let json = activity::set_activity(1, 1, state, 0);
        let mut strings = Vec::new();
        collect_strings(&json, "", &mut strings);
        for (key, text) in &strings {
            if key == "nonce" {
                assert!(text.bytes().all(|b| b.is_ascii_digit()), "{text}");
                continue;
            }
            assert!(allowed.contains(&text.as_str()), "{key} carries {text:?}");
            assert!(
                !text.contains('/') && !text.contains('\\'),
                "{text:?} looks like a path"
            );
        }
    }
}

/// Every string in `json`, with the key it sits under.
fn collect_strings(json: &Value, key: &str, out: &mut Vec<(String, String)>) {
    match json {
        Value::String(text) => out.push((key.to_owned(), text.clone())),
        Value::Object(map) => {
            for (k, v) in map {
                collect_strings(v, k, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_strings(item, key, out);
            }
        }
        _ => {}
    }
}

#[test]
fn a_client_id_must_be_digits_and_no_longer_than_a_snowflake() {
    assert!(is_valid_client_id("1234567890123456789"));
    assert!(!is_valid_client_id(""));
    assert!(!is_valid_client_id("12 34"));
    assert!(!is_valid_client_id("abc"));
    assert!(!is_valid_client_id(&"9".repeat(33)));
}

#[test]
fn the_build_id_is_present_exactly_when_the_variable_is_set_and_not_empty() {
    let set_and_not_empty = option_env!("FLARE_DISCORD_APP_ID").is_some_and(|id| !id.is_empty());
    assert_eq!(configured_client_id().is_some(), set_and_not_empty);
}

#[test]
fn an_absent_or_empty_client_id_is_a_no_op_not_started() {
    let missing = vec![PathBuf::from("/nonexistent/discord-ipc-0")];
    assert!(matches!(
        Presence::start_with("", 0, missing.clone()),
        Err(PresenceError::NotConfigured)
    ));
    assert!(matches!(
        Presence::start_with("not-a-number", 0, missing),
        Err(PresenceError::NotConfigured)
    ));
}

#[test]
fn the_throttle_sends_a_new_state_at_most_every_fifteen_seconds() {
    let start = Instant::now();
    let mut throttle = Throttle::default();
    assert!(
        throttle.due(PresenceState::Drawing, start),
        "the first state goes at once"
    );
    throttle.record(PresenceState::Drawing, start);
    assert!(
        !throttle.due(PresenceState::Drawing, start + Duration::from_secs(60)),
        "the same state is never resent"
    );
    let almost = start + MIN_UPDATE_GAP - Duration::from_millis(1);
    assert!(
        !throttle.due(PresenceState::Idle, almost),
        "a change inside the gap waits"
    );
    assert!(
        throttle.due(PresenceState::Idle, start + MIN_UPDATE_GAP),
        "a change at the gap goes"
    );
    throttle.forget();
    assert!(
        throttle.due(PresenceState::Drawing, start),
        "after forgetting, everything is due"
    );
}

#[cfg(unix)]
#[test]
fn the_candidates_follow_discords_directories_and_its_sandboxes() {
    let env = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some(OsString::from("/run/user/1000")),
        "TMPDIR" => Some(OsString::from("/run/user/1000")),
        "TMP" => Some(OsString::new()),
        _ => None,
    };
    let paths = socket::candidates(env);
    assert_eq!(paths[0], PathBuf::from("/run/user/1000/discord-ipc-0"));
    assert!(paths.contains(&PathBuf::from(
        "/run/user/1000/app/com.discordapp.Discord/discord-ipc-3"
    )));
    assert!(paths.contains(&PathBuf::from("/run/user/1000/snap.discord/discord-ipc-9")));
    assert!(
        paths.contains(&PathBuf::from("/tmp/discord-ipc-0")),
        "/tmp is always tried"
    );
    // Two directories (the runtime one, /tmp), each with ten listeners in three places; the
    // repeated TMPDIR is counted once and the empty TMP is ignored.
    assert_eq!(paths.len(), 2 * 10 * 3);
    let unique: std::collections::HashSet<_> = paths.iter().collect();
    assert_eq!(unique.len(), paths.len());
}
