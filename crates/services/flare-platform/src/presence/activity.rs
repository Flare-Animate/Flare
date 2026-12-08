//! The words Discord shows, and the commands that carry them. This is the whole of what leaves
//! the computer: no project name, file path, user name or text the person typed is ever built
//! here, and the tests hold it to that.

use serde_json::{Value, json};

/// The line under the application's name.
pub const DETAILS: &str = "Animating in Flare";
/// The asset key of the large picture. It must be uploaded to the Discord application under this
/// name; without it Discord shows the text alone.
pub const LARGE_IMAGE: &str = "flare";

/// What the person is doing, coarsely. Only these three exist, so nothing finer can leak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceState {
    Drawing,
    EditingTimeline,
    Idle,
}

impl PresenceState {
    /// The line under `DETAILS`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Drawing => "Drawing",
            Self::EditingTimeline => "Editing the timeline",
            Self::Idle => "Idle",
        }
    }
}

/// A client id is Discord's application id: digits only, and a snowflake is never longer than
/// 32 of them. Anything else is treated as not configured.
pub fn is_valid_client_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_digit())
}

/// The application id this build was given at compile time (`FLARE_DISCORD_APP_ID`). Absent or
/// empty means the feature is not configured, and it is never a compile error.
pub fn configured_client_id() -> Option<&'static str> {
    option_env!("FLARE_DISCORD_APP_ID").filter(|id| is_valid_client_id(id))
}

/// The handshake that opens a connection (opcode 0).
pub fn handshake(client_id: &str) -> Value {
    json!({ "v": 1, "client_id": client_id })
}

/// Shows `state` for the process `pid`, counting time from `started_at`.
pub fn set_activity(nonce: u64, pid: u32, state: PresenceState, started_at: u64) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": {
                "details": DETAILS,
                "state": state.label(),
                "timestamps": { "start": started_at },
                "assets": { "large_image": LARGE_IMAGE },
            },
        },
        "nonce": nonce.to_string(),
    })
}

/// Takes the status away (a null activity).
pub fn clear_activity(nonce: u64, pid: u32) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": pid, "activity": null },
        "nonce": nonce.to_string(),
    })
}
