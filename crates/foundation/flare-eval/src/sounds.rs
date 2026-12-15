//! When each sound starts, counting the sounds inside symbols: a cue on a layer of a symbol is
//! heard wherever an instance of that symbol shows the cue's frame, through every symbol it is
//! nested in, up to the scene. An instance can be kept silent, and so is everything inside it.
//! A graphic that loops starts its sounds again each time round, as it shows the frames again.

use std::collections::{HashMap, HashSet};

use flare_core::{SceneId, SoundId, SymbolId};
use flare_document::{Content, Document, Timeline};

/// How deep symbols inside symbols are followed for their sounds.
const MAX_DEPTH: usize = 16;
/// The most starts gathered, so a long loop of a short symbol cannot run away.
const MAX_STARTS: usize = 20_000;

/// A sound starting: which, and at which frame of the scene its beginning is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundStart {
    pub sound: SoundId,
    pub frame: u32,
}

/// Every sound the scene starts, its own cues and those inside the symbols its visible layers
/// show, in frame order.
pub fn sound_starts(document: &Document, scene: SceneId) -> Vec<SoundStart> {
    let Some(scene) = document.scenes().iter().find(|s| s.id() == scene) else {
        return Vec::new();
    };
    let mut gather = Gather {
        document,
        known: HashMap::new(),
        open: HashSet::new(),
    };
    let mut starts = gather.timeline(scene.timeline(), 0);
    starts.sort_by_key(|s| s.frame);
    starts
}

struct Gather<'a> {
    document: &'a Document,
    /// The starts of each symbol already gathered, in its own frames.
    known: HashMap<SymbolId, Vec<SoundStart>>,
    /// The symbols being gathered, so one inside itself is not followed round.
    open: HashSet<SymbolId>,
}

impl Gather<'_> {
    fn timeline(&mut self, timeline: &Timeline, depth: usize) -> Vec<SoundStart> {
        let mut out = Vec::new();
        for layer in timeline.layers().iter().filter(|l| l.is_visible()) {
            out.extend(layer.cues().iter().map(|cue| SoundStart {
                sound: cue.sound,
                frame: cue.start,
            }));
            if depth >= MAX_DEPTH {
                continue;
            }
            for span in layer.spans() {
                let Content::Instance(instance) = span.content() else {
                    continue;
                };
                if instance.silent() {
                    continue;
                }
                let Some(symbol) = self.document.symbol(instance.symbol()) else {
                    continue;
                };
                let inner = self.symbol(symbol.id(), symbol.timeline(), depth + 1);
                if inner.is_empty() {
                    continue;
                }
                let length = symbol.timeline().frame_count();
                let shown = |elapsed: u64| {
                    crate::child_frame(symbol.kind(), instance.playback(), elapsed, length)
                };
                let mut before = None;
                for elapsed in 0..u64::from(span.duration().get()) {
                    let local = shown(elapsed);
                    // A frame is entered when it was not the one shown just before.
                    if before != Some(local) {
                        let at = u64::from(span.start()) + elapsed;
                        let Ok(at) = u32::try_from(at) else { break };
                        out.extend(
                            inner
                                .iter()
                                .filter(|s| s.frame == local)
                                .map(|s| SoundStart {
                                    sound: s.sound,
                                    frame: at,
                                }),
                        );
                    }
                    before = Some(local);
                    if out.len() >= MAX_STARTS {
                        return out;
                    }
                }
            }
        }
        out.truncate(MAX_STARTS);
        out
    }

    fn symbol(&mut self, id: SymbolId, timeline: &Timeline, depth: usize) -> Vec<SoundStart> {
        if let Some(known) = self.known.get(&id) {
            return known.clone();
        }
        if !self.open.insert(id) {
            return Vec::new();
        }
        let starts = self.timeline(timeline, depth);
        self.open.remove(&id);
        self.known.insert(id, starts.clone());
        starts
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "sounds_tests.rs"]
mod tests;
