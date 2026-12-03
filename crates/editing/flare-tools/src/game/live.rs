//! A live, scriptless run: the world stepped one frame at a time under the keys a person holds,
//! so the scene view can show the game playing. Bounded: it stops after the run limit and keeps
//! only the latest events.

use std::collections::VecDeque;

use flare_document::Document;
use flare_game::{Event, GameError, GameSpec, Input, Key, MAX_RUN_FRAMES, World};

use super::scene::{SceneItem, live_items};

/// The most recent events a live run remembers.
pub const KEPT_EVENTS: usize = 64;

/// A game being played from its description. The description it was started from is kept, so
/// editing the document while it runs does not change the run; a stop and a start does.
#[derive(Debug, Clone)]
pub struct LiveRun {
    spec: GameSpec,
    world: World,
    events: VecDeque<(u64, Event)>,
}

impl LiveRun {
    /// Starts the document's game at `frames_per_second`. Refused when the project has no game
    /// or the description does not hold together.
    pub fn start(document: &Document, frames_per_second: f64) -> Result<Self, GameError> {
        let spec = document.game().cloned().ok_or_else(|| {
            GameError::BadInput("the project has no game; add an entity first".to_owned())
        })?;
        let world = World::from_spec(&spec, frames_per_second)?;
        Ok(Self {
            spec,
            world,
            events: VecDeque::new(),
        })
    }

    /// Steps one frame under the keys held. Returns how many events it made. Past the run limit
    /// it is refused and the run stays as it was.
    pub fn step(&mut self, keys: &[Key]) -> Result<usize, GameError> {
        if self.world.steps() >= u64::from(MAX_RUN_FRAMES) {
            return Err(GameError::TooManyFrames);
        }
        let events = self.world.step(&Input::with_keys(keys.iter().copied()))?;
        let frame = self.world.steps();
        let made = events.len();
        for event in events {
            if self.events.len() == KEPT_EVENTS {
                self.events.pop_front();
            }
            self.events.push_back((frame, event));
        }
        Ok(made)
    }

    /// Frames stepped so far.
    #[must_use]
    pub fn frames(&self) -> u64 {
        self.world.steps()
    }

    /// The entities where the run has them now.
    #[must_use]
    pub fn items(&self) -> Vec<SceneItem> {
        live_items(&self.spec, &self.world)
    }

    /// The latest events, oldest first, each with its frame.
    pub fn events(&self) -> impl Iterator<Item = &(u64, Event)> {
        self.events.iter()
    }
}
