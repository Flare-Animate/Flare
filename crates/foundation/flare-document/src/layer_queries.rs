//! Questions about layers that more than one part of Flare asks, answered from the document alone.

use std::collections::HashSet;

use flare_core::{LayerId, SoundId};

use crate::{Document, Layer, SoundCue, Timeline};

impl Document {
    /// The sounds that only the cues of `layer` play, in any scene or symbol: what removing the
    /// layer would leave unused. A video's sound is never among them: it goes with the video.
    pub fn sounds_only_played_by(&self, layer: LayerId) -> Vec<SoundId> {
        let timelines = self
            .scenes()
            .iter()
            .map(|s| s.timeline())
            .chain(self.symbols().iter().map(|s| s.timeline()));
        let (mut own, mut elsewhere) = (Vec::new(), self.video_sounds().collect::<HashSet<_>>());
        for timeline in timelines {
            for l in timeline.layers() {
                if l.id() == layer {
                    own.extend(l.cues().iter().map(|c| c.sound));
                } else {
                    elsewhere.extend(l.cues().iter().map(|c| c.sound));
                }
            }
        }
        own.sort_by_key(|id| *id.as_uuid());
        own.dedup();
        own.retain(|id| !elsewhere.contains(id));
        own
    }
}

impl Timeline {
    /// Every sound cue of every layer, top layer first, each with the layer it is on.
    pub fn cues(&self) -> impl Iterator<Item = (&Layer, &SoundCue)> {
        self.layers()
            .iter()
            .flat_map(|layer| layer.cues().iter().map(move |cue| (layer, cue)))
    }

    /// The cues that are heard: those of layers that are not muted, by themselves or by a
    /// folder they are in. What a publish or an export plays.
    pub fn heard_cues(&self) -> impl Iterator<Item = (&Layer, &SoundCue)> {
        self.cues().filter(|(layer, _)| !self.is_muted(layer))
    }

    /// Whether `layer` is muted, or sits in a muted folder. The climb is bounded by the list.
    pub fn is_muted(&self, layer: &Layer) -> bool {
        let mut here = Some(layer);
        for _ in 0..=self.layers().len() {
            let Some(current) = here else { return false };
            if current.is_muted() {
                return true;
            }
            here = current
                .parent()
                .and_then(|id| self.layers().iter().find(|l| l.id() == id));
        }
        false
    }

    /// The folders `layer` could go into: those above it, other than the one it is in.
    pub fn folders_for(&self, layer: LayerId) -> Vec<&Layer> {
        let layers = self.layers();
        let Some(position) = layers.iter().position(|l| l.id() == layer) else {
            return Vec::new();
        };
        let current = layers[position].parent();
        layers[..position]
            .iter()
            .filter(|l| l.is_folder() && Some(l.id()) != current)
            .collect()
    }
}

#[cfg(test)]
#[path = "layer_queries_tests.rs"]
mod tests;
