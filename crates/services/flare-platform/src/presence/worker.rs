//! The thread that owns the connection. It connects, shakes hands, sends the newest state no more
//! often than the throttle allows, and reconnects with backoff. It reports nothing to the app: a
//! failure only means no status is shown until the next attempt.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::Shared;
use super::activity::{self, PresenceState};
use super::frame::{self, FrameError, OP_CLOSE, OP_FRAME, OP_HANDSHAKE};
use super::socket::{self, Hangup};
use super::throttle::Throttle;

const TICK: Duration = Duration::from_millis(250);
const HANDSHAKE_WAIT: Duration = Duration::from_secs(3);
const FIRST_RETRY: Duration = Duration::from_secs(5);
/// Never try to connect more often than this.
const MAX_RETRY: Duration = Duration::from_secs(30);
/// Frames Discord sends after the handshake are drained, so its pipe never fills; this bounds
/// what waits for the worker to look at them.
const INBOX_DEPTH: usize = 16;

enum Inbound {
    Frame(Value),
    Closed,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum OpenError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error("Discord did not say it was ready")]
    NotReady,
}

/// An open, handshaken connection and the reader that drains it.
pub(super) struct Connection {
    writer: Box<dyn io::Write + Send>,
    inbox: Receiver<Inbound>,
    _hangup: Hangup,
}

impl Connection {
    pub(super) fn open(path: &Path, client_id: &str) -> Result<Self, OpenError> {
        let mut pipe = socket::open(path)?;
        frame::write(
            &mut pipe.writer,
            OP_HANDSHAKE,
            &activity::handshake(client_id),
        )?;
        let (tx, inbox) = mpsc::sync_channel(INBOX_DEPTH);
        let mut reader = pipe.reader;
        thread::Builder::new()
            .name("flare-presence-read".to_owned())
            .spawn(move || read_until_closed(&mut *reader, &tx))?;
        let connection = Self {
            writer: pipe.writer,
            inbox,
            _hangup: pipe.hangup,
        };
        match connection.inbox.recv_timeout(HANDSHAKE_WAIT) {
            Ok(Inbound::Frame(json)) if is_ready(&json) => Ok(connection),
            Ok(Inbound::Frame(_)) => Err(OpenError::NotReady),
            Ok(Inbound::Closed) | Err(_) => Err(OpenError::NotReady),
        }
    }

    /// Whether the connection has ended, after draining what Discord sent.
    fn has_ended(&self) -> bool {
        loop {
            match self.inbox.try_recv() {
                Ok(Inbound::Frame(_)) => continue,
                Ok(Inbound::Closed) | Err(TryRecvError::Disconnected) => return true,
                Err(TryRecvError::Empty) => return false,
            }
        }
    }

    fn send(&mut self, op: u32, json: &Value) -> Result<(), FrameError> {
        frame::write(&mut self.writer, op, json)
    }
}

/// Discord answers a good handshake with a READY event; anything else is a refusal.
fn is_ready(json: &Value) -> bool {
    json.get("evt").and_then(Value::as_str) == Some("READY")
}

/// Reads frames until the connection ends or a frame is refused, then says so.
fn read_until_closed(reader: &mut (dyn io::Read + Send), tx: &SyncSender<Inbound>) {
    loop {
        match frame::read(reader) {
            Ok(frame::Frame { json, .. }) => {
                if tx.send(Inbound::Frame(json)).is_err() {
                    return;
                }
            }
            Err(_) => {
                let _ = tx.send(Inbound::Closed);
                return;
            }
        }
    }
}

pub(super) struct Session {
    client_id: String,
    started_at: u64,
    candidates: Vec<PathBuf>,
    connection: Option<Connection>,
    /// The newest state asked for; sent when the throttle allows.
    desired: Option<PresenceState>,
    throttle: Throttle,
    next_attempt: Instant,
    retry: Duration,
    nonce: u64,
}

impl Session {
    pub(super) fn new(client_id: String, started_at: u64, candidates: Vec<PathBuf>) -> Self {
        let nonce_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or_else(|_| Instant::now().elapsed().as_nanos() as u64)
            ^ u64::from(std::process::id());
        Self {
            client_id,
            started_at,
            candidates,
            connection: None,
            desired: None,
            throttle: Throttle::default(),
            next_attempt: Instant::now(),
            retry: FIRST_RETRY,
            // Nonce values only need to be unique across sends in this session; seed from runtime
            // state instead of caller input or literals, then increment per message.
            nonce: nonce_seed,
        }
    }

    /// One pass of the worker: keep the connection, connect if a state is wanted, and send.
    fn tick(&mut self, now: Instant) {
        if self.connection.as_ref().is_some_and(Connection::has_ended) {
            self.lost(now);
        }
        let Some(state) = self.desired else { return };
        if self.connection.is_none() {
            if now >= self.next_attempt {
                self.connect(now);
            }
            return;
        }
        if self.throttle.due(state, now) {
            self.send_state(state, now);
        }
    }

    fn connect(&mut self, now: Instant) {
        let client_id = &self.client_id;
        let found = self
            .candidates
            .iter()
            .find_map(|path| Connection::open(path, client_id).ok());
        match found {
            Some(connection) => {
                self.connection = Some(connection);
                self.throttle.forget();
                self.retry = FIRST_RETRY;
            }
            None => {
                self.next_attempt = now + self.retry;
                self.retry = (self.retry * 2).min(MAX_RETRY);
            }
        }
    }

    fn send_state(&mut self, state: PresenceState, now: Instant) {
        self.nonce += 1;
        let command =
            activity::set_activity(self.nonce, std::process::id(), state, self.started_at);
        let sent = self
            .connection
            .as_mut()
            .is_some_and(|connection| connection.send(OP_FRAME, &command).is_ok());
        if sent {
            self.throttle.record(state, now);
        } else {
            self.lost(now);
        }
    }

    /// The connection is gone: try again after the first delay.
    fn lost(&mut self, now: Instant) {
        self.connection = None;
        self.retry = FIRST_RETRY;
        self.next_attempt = now + FIRST_RETRY;
    }

    /// Takes the status away and says goodbye, if connected.
    pub(super) fn close(&mut self) {
        let Some(mut connection) = self.connection.take() else {
            return;
        };
        self.nonce += 1;
        let _ = connection.send(
            OP_FRAME,
            &activity::clear_activity(self.nonce, std::process::id()),
        );
        let _ = connection.send(OP_CLOSE, &json!({ "code": 1000, "message": "" }));
    }
}

/// The worker's loop, until the owner stops it or drops it.
pub(super) fn run(shared: Arc<Shared>, mut session: Session, done: mpsc::Sender<()>) {
    while !shared.stop.load(Ordering::Acquire) {
        if let Ok(mut latest) = shared.latest.lock()
            && let Some(state) = latest.take()
        {
            session.desired = Some(state);
        }
        session.tick(Instant::now());
        thread::sleep(TICK);
    }
    session.close();
    let _ = done.send(());
}
