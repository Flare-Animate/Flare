//! The presence against a fake Discord: a Unix socket in a temporary directory that answers the
//! handshake as Discord does, and records what it is sent.

#![allow(clippy::expect_used)]

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::Presence;
use super::activity::PresenceState;
use super::frame::{self, Frame, MAX_FRAME_BYTES, OP_CLOSE, OP_FRAME};
use super::worker::{Connection, OpenError};

// Long enough for the change that waits out the 15 s throttle gap.
const WAIT: Duration = Duration::from_secs(30);

/// A fake listener at `dir/discord-ipc-0`. `script` runs on the one connection it accepts, and
/// the frames it reads come back on the receiver.
fn fake_discord(
    script: impl FnOnce(&mut UnixStream, &mpsc::Sender<Frame>) + Send + 'static,
) -> (tempfile::TempDir, PathBuf, Receiver<Frame>) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("discord-ipc-0");
    let listener = UnixListener::bind(&path).expect("binds");
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        script(&mut stream, &tx);
    });
    (dir, path, rx)
}

/// Answers the handshake like Discord does, then records every frame until the client goes.
fn answer_ready(stream: &mut UnixStream, seen: &mpsc::Sender<Frame>) {
    let Ok(handshake) = frame::read(stream) else {
        return;
    };
    let _ = seen.send(handshake);
    let ready = json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}});
    let _ = stream.write_all(&frame::encode(OP_FRAME, &ready).expect("encodes"));
    while let Ok(next) = frame::read(stream) {
        let _ = seen.send(next);
    }
}

fn next(rx: &Receiver<Frame>) -> Frame {
    rx.recv_timeout(WAIT).expect("Discord received a frame")
}

#[test]
fn the_handshake_then_the_activity_reach_discord() {
    let (_dir, path, rx) = fake_discord(answer_ready);
    let mut presence = Presence::start_with("4242", 1_700_000_000, vec![path]).expect("starts");
    presence.set_state(PresenceState::Drawing);

    let handshake = next(&rx);
    assert_eq!(handshake.op, 0);
    assert_eq!(handshake.json, json!({"v": 1, "client_id": "4242"}));

    let activity = next(&rx);
    assert_eq!(activity.op, OP_FRAME);
    assert_eq!(activity.json["cmd"], "SET_ACTIVITY");
    assert_eq!(activity.json["args"]["pid"], std::process::id());
    assert_eq!(activity.json["args"]["activity"]["state"], "Drawing");
    assert_eq!(
        activity.json["args"]["activity"]["timestamps"]["start"],
        1_700_000_000u64
    );
    presence.stop();
}

#[test]
fn stopping_clears_the_status_and_says_goodbye() {
    let (_dir, path, rx) = fake_discord(answer_ready);
    let mut presence = Presence::start_with("4242", 0, vec![path]).expect("starts");
    presence.set_state(PresenceState::Idle);
    let _handshake = next(&rx);
    let _shown = next(&rx);
    presence.stop();

    let clear = next(&rx);
    assert_eq!(clear.json["cmd"], "SET_ACTIVITY");
    assert_eq!(clear.json["args"]["activity"], serde_json::Value::Null);
    let goodbye = next(&rx);
    assert_eq!(goodbye.op, OP_CLOSE);
}

#[test]
fn a_repeated_state_is_sent_once_and_a_change_waits_for_the_gap() {
    let (_dir, path, rx) = fake_discord(answer_ready);
    let mut presence = Presence::start_with("4242", 0, vec![path]).expect("starts");
    presence.set_state(PresenceState::Drawing);
    presence.set_state(PresenceState::Drawing);
    let _handshake = next(&rx);
    let first = next(&rx);
    assert_eq!(first.json["args"]["activity"]["state"], "Drawing");
    let started = Instant::now();
    presence.set_state(PresenceState::EditingTimeline);
    let second = next(&rx);
    assert_eq!(
        second.json["args"]["activity"]["state"],
        "Editing the timeline"
    );
    assert!(
        started.elapsed() + Duration::from_millis(50) >= super::throttle::MIN_UPDATE_GAP,
        "the change went out before the gap"
    );
    presence.stop();
}

#[test]
fn a_refusing_discord_is_not_connected_to() {
    let (_dir, path, _rx) = fake_discord(|stream, _seen| {
        // The handshake is read first: a socket closed under it makes its write fail instead.
        let _ = frame::read(stream);
        // A reply that is not the READY event: Discord refusing the client.
        let refused = json!({"code": 4000, "message": "invalid client id"});
        let _ = stream.write_all(&frame::encode(OP_CLOSE, &refused).expect("encodes"));
    });
    let error = Connection::open(&path, "4242").err().expect("refused");
    assert!(matches!(error, OpenError::NotReady));
}

#[test]
fn an_oversized_reply_from_discord_is_refused_without_reading_it() {
    let (_dir, path, _rx) = fake_discord(|stream, _seen| {
        // The handshake is read first: a socket closed under it makes its write fail instead.
        let _ = frame::read(stream);
        let mut header = Vec::new();
        header.extend_from_slice(&1u32.to_le_bytes());
        header.extend_from_slice(&((MAX_FRAME_BYTES as u32) + 1).to_le_bytes());
        let _ = stream.write_all(&header);
    });
    // The reader gives up on the frame and reports the connection closed, so the handshake
    // fails; nothing of the oversized payload is ever allocated.
    let error = Connection::open(&path, "4242").err().expect("refused");
    assert!(matches!(error, OpenError::NotReady));
}

#[test]
fn without_discord_nothing_fails_and_stopping_still_returns() {
    let missing = std::env::temp_dir().join("flare-no-such-discord-ipc-0");
    let mut presence = Presence::start_with("4242", 0, vec![missing]).expect("starts");
    presence.set_state(PresenceState::Drawing);
    let started = Instant::now();
    presence.stop();
    assert!(started.elapsed() < Duration::from_secs(3));
}
