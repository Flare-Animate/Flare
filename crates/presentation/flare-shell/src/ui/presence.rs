//! Discord Rich Presence in the window: the shell keeps a presence running while the person
//! wants one, and tells it what the editor is doing. The protocol, the throttle and what is sent
//! are `flare_platform::presence`'s; this only maps the workspace onto them.

use flare_animate::{PresenceSupport, Tool, Workspace};
use flare_platform::presence::{self, Presence, PresenceState};

/// What this desktop can do about Discord, for the Preferences window.
pub(super) fn support() -> PresenceSupport {
    if !presence::SUPPORTED {
        PresenceSupport::Device
    } else if presence::configured_client_id().is_none() {
        PresenceSupport::NotBuilt
    } else {
        PresenceSupport::Available
    }
}

/// The coarse state the status shows: playback, drawing, or editing the rest of the timeline.
pub(super) fn state_of(playing: bool, tool: Tool) -> PresenceState {
    if playing {
        PresenceState::Idle
    } else if tool.draws() {
        PresenceState::Drawing
    } else {
        PresenceState::EditingTimeline
    }
}

/// Seconds since the Unix epoch, or 0 if the clock is before it.
pub(super) fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The running presence, if any. Turning the preference off drops it, which clears the status
/// and disconnects.
#[derive(Default)]
pub(super) struct Status {
    presence: Option<Presence>,
    /// A start that failed is not retried every frame; the next toggle tries again.
    failed: bool,
}

impl Status {
    /// Brings the presence in line with the preference, and gives it the current state.
    pub(super) fn sync(&mut self, workspace: &Workspace, started_at: u64) {
        if !workspace.presence_wanted() {
            self.presence = None;
            self.failed = false;
            return;
        }
        if self.presence.is_none()
            && !self.failed
            && let Some(client_id) = presence::configured_client_id()
        {
            match Presence::start(client_id, started_at) {
                Ok(started) => self.presence = Some(started),
                Err(error) => {
                    eprintln!("Discord status is off: {error}");
                    self.failed = true;
                }
            }
        }
        if let Some(presence) = &mut self.presence {
            presence.set_state(state_of(workspace.is_playing(), workspace.tool()));
        }
    }

    /// Clears the status and waits briefly for Discord to hear it, at quit.
    pub(super) fn stop(&mut self) {
        if let Some(presence) = self.presence.take() {
            presence.stop();
        }
    }
}
