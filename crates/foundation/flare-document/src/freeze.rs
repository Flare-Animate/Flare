//! Keyframes frozen for export: Modify > Timeline > Freeze Effects for Export turns keyframes
//! whose look a SWF or an Animate file cannot hold (layer effects, deformers) into what those
//! formats can: pictures with the effects drawn in, or plain shapes already bent. The keyframes
//! they replaced are kept, so Unfreeze Effects puts them back to be changed again.
//!
//! One run of frozen keyframes replaces one run of keyframes. Its first keyframe holds the
//! originals; the ones after it are marked frozen and hold nothing more, so a keyframe made by
//! splitting the first one carries the same originals and is told apart by being equal to it.

use std::sync::Arc;

use thiserror::Error;

use crate::FrameSpan;

/// Most keyframes one frozen run keeps to put back.
pub const MAX_FROZEN_ORIGINALS: usize = 10_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FreezeError {
    #[error("a frozen run must keep the keyframes it replaced")]
    NoOriginals,
    #[error("a frozen run keeps at most {MAX_FROZEN_ORIGINALS} keyframes, this one {0}")]
    TooManyOriginals(usize),
    #[error("the keyframes a frozen run keeps overlap or are out of order at frame {0}")]
    OriginalsOutOfOrder(u32),
    #[error("the keyframes a frozen run keeps cannot themselves be frozen")]
    FrozenOriginal,
}

/// What a frozen keyframe knows: the keyframes its run replaced (on the run's first keyframe
/// only), and whether the layer's effects are drawn into its pictures.
#[derive(Debug, Clone, PartialEq)]
pub struct Frozen {
    /// The replaced keyframes at the frames they had, oldest first; empty after the first.
    /// Shared, so copying the keyframe (an undo step, a split) copies none of them.
    original: Arc<[FrameSpan]>,
    /// The layer's effects are in the pictures, so they must not run over them again.
    effects_drawn: bool,
}

impl Frozen {
    /// The first keyframe of a run, keeping `original`: in order, not overlapping, not frozen.
    pub fn first(original: Vec<FrameSpan>, effects_drawn: bool) -> Result<Self, FreezeError> {
        if original.is_empty() {
            return Err(FreezeError::NoOriginals);
        }
        if original.len() > MAX_FROZEN_ORIGINALS {
            return Err(FreezeError::TooManyOriginals(original.len()));
        }
        if original.iter().any(|s| s.frozen().is_some()) {
            return Err(FreezeError::FrozenOriginal);
        }
        for pair in original.windows(2) {
            if u64::from(pair[1].start()) < pair[0].end() {
                return Err(FreezeError::OriginalsOutOfOrder(pair[1].start()));
            }
        }
        Ok(Self {
            original: original.into(),
            effects_drawn,
        })
    }

    /// A keyframe after the first of its run.
    pub fn later(effects_drawn: bool) -> Self {
        Self {
            original: Arc::from([]),
            effects_drawn,
        }
    }

    /// The keyframes the run replaced, at the frames they had; empty after the run's first.
    pub fn original(&self) -> &[FrameSpan] {
        &self.original
    }

    /// Whether this is the first keyframe of its run, which keeps the originals.
    pub fn is_first(&self) -> bool {
        !self.original.is_empty()
    }

    /// Whether the layer's effects are drawn into this keyframe's pictures.
    pub fn effects_drawn(&self) -> bool {
        self.effects_drawn
    }

    /// How many frames the originals took, from the first one's start to the last one's end.
    pub fn original_frames(&self) -> u64 {
        match (self.original.first(), self.original.last()) {
            (Some(first), Some(last)) => last.end() - u64::from(first.start()),
            _ => 0,
        }
    }
}

impl FrameSpan {
    /// The same keyframe frozen for export (`None`: an ordinary keyframe).
    #[must_use]
    pub fn with_frozen(mut self, frozen: Option<Frozen>) -> Self {
        self.frozen = frozen.map(Box::new);
        self
    }

    /// What the keyframe keeps when it is frozen for export.
    pub fn frozen(&self) -> Option<&Frozen> {
        self.frozen.as_deref()
    }
}
