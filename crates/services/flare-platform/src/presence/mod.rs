//! Discord Rich Presence: a line of status in the person's Discord profile that says Flare is
//! open and what kind of work it is doing. It speaks Discord's local IPC protocol to the Discord
//! app on this computer, and sends only the fixed words in `activity.rs` (see docs/DISCORD.md).
//!
//! Everything runs on a thread of its own. The app hands over the newest state and never waits
//! for Discord; a missing or refusing Discord is silent and is retried with backoff.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

mod activity;
mod frame;
mod socket;
mod throttle;
mod worker;

#[cfg(test)]
mod tests;
#[cfg(all(test, unix))]
mod tests_socket;

pub use activity::{PresenceState, configured_client_id, is_valid_client_id};
pub use throttle::MIN_UPDATE_GAP;

/// Whether this operating system has the Discord desktop app's IPC at all. Phones do not.
pub const SUPPORTED: bool = cfg!(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows"
));

/// How long stopping waits for the goodbye to reach Discord. Quitting must not hang on it.
const STOP_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum PresenceError {
    #[error("Discord Rich Presence is not configured in this build")]
    NotConfigured,
    #[error("could not start the Discord presence thread: {0}")]
    Spawn(#[source] std::io::Error),
}

/// The newest state the app wants shown, and the stop flag, shared with the worker thread.
#[derive(Default)]
struct Shared {
    latest: Mutex<Option<PresenceState>>,
    stop: AtomicBool,
}

/// A running presence. Dropping it stops the worker, which clears the status and disconnects;
/// `stop` does the same and waits briefly for that to reach Discord (used at quit).
pub struct Presence {
    shared: Arc<Shared>,
    done: mpsc::Receiver<()>,
    last: Option<PresenceState>,
}

impl Presence {
    /// Starts the presence for the Discord application `client_id`, with the session that began
    /// at `started_at` (seconds since the Unix epoch). Nothing is connected until a state is set.
    pub fn start(client_id: &str, started_at: u64) -> Result<Self, PresenceError> {
        Self::start_with(
            client_id,
            started_at,
            socket::candidates(|name| std::env::var_os(name)),
        )
    }

    /// `start`, with the places Discord may be listening given (tests point them at a socket of
    /// their own).
    fn start_with(
        client_id: &str,
        started_at: u64,
        candidates: Vec<std::path::PathBuf>,
    ) -> Result<Self, PresenceError> {
        if !is_valid_client_id(client_id) {
            return Err(PresenceError::NotConfigured);
        }
        let shared = Arc::new(Shared::default());
        let (done_tx, done_rx) = mpsc::channel();
        let session = worker::Session::new(client_id.to_owned(), started_at, candidates);
        let worker_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("flare-presence".to_owned())
            .spawn(move || worker::run(worker_shared, session, done_tx))
            .map_err(PresenceError::Spawn)?;
        Ok(Self {
            shared,
            done: done_rx,
            last: None,
        })
    }

    /// Asks for `state` to be shown. Repeating the state already asked for does nothing; the
    /// worker sends a change no more often than `MIN_UPDATE_GAP`.
    pub fn set_state(&mut self, state: PresenceState) {
        if self.last == Some(state) {
            return;
        }
        self.last = Some(state);
        if let Ok(mut latest) = self.shared.latest.lock() {
            *latest = Some(state);
        }
    }

    /// Clears the status, disconnects, and waits up to `STOP_WAIT` for that to be sent.
    pub fn stop(self) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.done.recv_timeout(STOP_WAIT);
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        // The worker notices within a tick, clears the status and exits on its own.
        self.shared.stop.store(true, Ordering::Release);
    }
}
