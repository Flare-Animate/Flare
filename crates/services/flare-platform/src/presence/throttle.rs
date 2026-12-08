//! How often a new state may be sent. The status is a glance, not a stream: a change goes out at
//! most once per `MIN_UPDATE_GAP`, and the same state is never sent twice in a row.

use std::time::{Duration, Instant};

use super::PresenceState;

pub const MIN_UPDATE_GAP: Duration = Duration::from_secs(15);

#[derive(Debug, Default)]
pub struct Throttle {
    sent: Option<(PresenceState, Instant)>,
}

impl Throttle {
    /// Whether `state` may be sent now.
    pub fn due(&self, state: PresenceState, now: Instant) -> bool {
        match self.sent {
            None => true,
            Some((last, _)) if last == state => false,
            Some((_, at)) => now.saturating_duration_since(at) >= MIN_UPDATE_GAP,
        }
    }

    /// Notes that `state` was sent at `now`.
    pub fn record(&mut self, state: PresenceState, now: Instant) {
        self.sent = Some((state, now));
    }

    /// Forgets what was sent, as after a new connection, which must be told everything again.
    pub fn forget(&mut self) {
        self.sent = None;
    }
}
