//! Freeze Effects for Export: keyframes whose look a SWF or an Animate file cannot hold become
//! what those formats can, and Unfreeze Effects puts the keyframes back (see
//! `flare_document::Frozen`).
//!
//! A keyframe on a layer with effects becomes pictures with the effects drawn in; a keyframe
//! that is only bent by a deformer becomes plain shapes, already bent, so it stays vector.
//! Either way a tween becomes one keyframe for each frame that looks different, and symbols are
//! broken apart into what they draw. Drawing pictures needs a renderer, which this crate does
//! not have, so the work is in halves: [`plan`] says which keyframes to freeze, a renderer says
//! what each frame looks like ([`FrozenStep`]), and [`freeze_commands`] makes the edit, one undo
//! step. [`flatten`] turns an evaluated frame into shapes for the vector half.

mod flatten;
mod unfreeze;

pub use flatten::flatten;
pub use unfreeze::unfreeze;

use std::collections::HashMap;
use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{BitmapId, InstanceId, LayerId, SceneId, Transform2D};
use flare_document::{
    Bitmap, BitmapInstance, Content, Document, FrameSpan, Frozen, Layer, MAX_ELEMENTS, Tween,
};
use glamx::DAffine2;
use thiserror::Error;

use crate::common::scene_timeline;

/// Most frames one freeze draws: each may be a picture the size of the stage.
pub const MAX_FROZEN_FRAMES: u64 = 3_000;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FreezeError {
    #[error("there is no such layer in the scene")]
    NoSuchLayer,
    #[error("the layer \"{0}\" is locked")]
    Locked(String),
    #[error(
        "nothing to freeze: the selected keyframes have no layer effects and no deformer, or are frozen already"
    )]
    NothingToFreeze,
    #[error("nothing to unfreeze: no selected keyframe is frozen")]
    NothingToUnfreeze,
    #[error("freezing would draw {0} frames; freeze at most {MAX_FROZEN_FRAMES} at a time")]
    TooManyFrames(u64),
    #[error("frame {frame} draws more than {MAX_ELEMENTS} shapes, more than a keyframe holds")]
    TooManyShapes { frame: u32 },
    #[error("the drawn frames do not match the plan")]
    Mismatch,
    #[error("the frozen keyframes are not valid: {0}")]
    Invalid(String),
}

/// Frames `first..=last` (counted from 0) of one layer, as the timeline selects them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreezeTarget {
    pub layer: LayerId,
    pub first: u32,
    pub last: u32,
}

/// One keyframe to freeze, with how: pictures (`pixels`) or shapes.
#[derive(Debug, Clone, PartialEq)]
pub struct FreezeWork {
    pub layer: LayerId,
    /// The keyframe as it is now, which the frozen run keeps.
    pub span: FrameSpan,
    /// The layer has effects, so each frame is drawn into a picture with them.
    pub pixels: bool,
}

impl FreezeWork {
    /// The frames to look at, from the keyframe's first to its last.
    pub fn frames(&self) -> std::ops::Range<u32> {
        let end = u32::try_from(self.span.end()).unwrap_or(u32::MAX);
        self.span.start()..end
    }
}

/// What some frames of a frozen keyframe look like, for `frames` frames in a row.
#[derive(Debug, Clone, PartialEq)]
pub struct FrozenStep {
    pub frames: NonZeroU32,
    pub look: FrozenLook,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FrozenLook {
    /// Nothing shows.
    Empty,
    /// Elements in the layer's space, bottom first (see [`flatten`]).
    Elements(Vec<Content>),
    /// A picture (straight alpha) and the matrix from its pixels to the layer's space.
    Picture { bitmap: Bitmap, matrix: DAffine2 },
}

/// The first frames of `layer`'s keyframes frozen for export, as `info` lists them.
pub fn frozen_starts(layer: &Layer) -> Vec<u32> {
    layer
        .spans()
        .iter()
        .filter(|s| s.frozen().is_some())
        .map(FrameSpan::start)
        .collect()
}

/// Whether the layer's effects change what it draws.
pub fn has_effects(layer: &Layer) -> bool {
    layer.effects().is_some_and(|g| !g.is_identity())
}

/// Whether the keyframe is bent: by its own deformer, one of its instances', or on a tween the
/// next keyframe's that it bends toward.
fn bent(layer: &Layer, span: &FrameSpan) -> bool {
    let own = |s: &FrameSpan| {
        s.deformer().is_some()
            || s.elements().any(|c| match c {
                Content::Instance(i) => i.deformer().is_some(),
                _ => false,
            })
    };
    own(span) || (span.tween() != Tween::None && layer.span_at_start(span.end()).is_some_and(own))
}

/// The keyframes of `targets` to freeze: every keyframe a selected frame falls in, on a layer
/// with effects or bent by a deformer, that is not frozen already. A tween that leads into one
/// of them is frozen as well, since it could not tween into a picture.
pub fn plan(
    document: &Document,
    scene: SceneId,
    targets: &[FreezeTarget],
) -> Result<Vec<FreezeWork>, FreezeError> {
    let layers = scene_timeline(document, scene)
        .ok_or(FreezeError::NoSuchLayer)?
        .layers();
    let mut work = Vec::new();
    let mut frames = 0u64;
    let mut seen: Vec<LayerId> = Vec::new();
    for target in targets {
        if seen.contains(&target.layer) {
            continue;
        }
        let layer = layers
            .iter()
            .find(|l| l.id() == target.layer)
            .ok_or(FreezeError::NoSuchLayer)?;
        // Ranges of one layer are taken together, so a keyframe is planned once.
        let picked: Vec<(u32, u32)> = targets
            .iter()
            .filter(|t| t.layer == target.layer)
            .map(|t| (t.first.min(t.last), t.first.max(t.last)))
            .collect();
        seen.push(target.layer);
        if !layer.is_visible()
            || layer.is_camera()
            || layer.is_folder()
            || layer.is_mask()
            || layer.is_guide()
        {
            continue;
        }
        let pixels = has_effects(layer);
        let spans = layer.spans();
        let mut wanted: Vec<bool> = spans
            .iter()
            .map(|s| {
                let touched = picked
                    .iter()
                    .any(|&(a, b)| u64::from(a) < s.end() && b >= s.start());
                touched
                    && s.frozen().is_none()
                    && !matches!(s.content(), Content::Empty)
                    && (pixels || bent(layer, s))
            })
            .collect();
        for i in (0..spans.len().saturating_sub(1)).rev() {
            if wanted[i + 1]
                && !wanted[i]
                && spans[i].tween() != Tween::None
                && spans[i].frozen().is_none()
                && spans[i].end() == u64::from(spans[i + 1].start())
            {
                wanted[i] = true;
            }
        }
        if wanted.iter().any(|w| *w) && layer.is_locked() {
            return Err(FreezeError::Locked(layer.name().to_owned()));
        }
        for (span, _) in spans.iter().zip(&wanted).filter(|(_, w)| **w) {
            frames += u64::from(span.duration().get());
            work.push(FreezeWork {
                layer: layer.id(),
                span: span.clone(),
                pixels,
            });
        }
    }
    if frames > MAX_FROZEN_FRAMES {
        return Err(FreezeError::TooManyFrames(frames));
    }
    if work.is_empty() {
        return Err(FreezeError::NothingToFreeze);
    }
    Ok(work)
}

/// The edit that puts the frozen keyframes in place of the planned ones: `steps[i]` says what
/// `work[i]`'s frames look like, and must take as many frames as its keyframe. Pictures that
/// look the same are kept once in the library. One batch, so one undo step.
pub fn freeze_commands(
    document: &Document,
    scene: SceneId,
    work: &[FreezeWork],
    steps: Vec<Vec<FrozenStep>>,
) -> Result<Vec<Command>, FreezeError> {
    if steps.len() != work.len() {
        return Err(FreezeError::Mismatch);
    }
    let mut commands = Vec::new();
    let mut pictures: HashMap<[u8; 32], BitmapId> = document
        .bitmaps()
        .iter()
        .map(|b| (*b.content_hash(), b.id()))
        .collect();
    for (job, steps) in work.iter().zip(steps) {
        let total: u64 = steps.iter().map(|s| u64::from(s.frames.get())).sum();
        if total != u64::from(job.span.duration().get()) {
            return Err(FreezeError::Mismatch);
        }
        commands.push(Command::RemoveSpan {
            scene,
            layer: job.layer,
            start: job.span.start(),
        });
        let mut start = job.span.start();
        for (index, step) in steps.into_iter().enumerate() {
            let elements = match step.look {
                FrozenLook::Empty => vec![Content::Empty],
                FrozenLook::Elements(elements) if elements.is_empty() => vec![Content::Empty],
                FrozenLook::Elements(elements) => elements,
                FrozenLook::Picture { bitmap, matrix } => {
                    let id = *pictures.entry(*bitmap.content_hash()).or_insert_with(|| {
                        let id = bitmap.id();
                        commands.push(Command::AddBitmap(bitmap));
                        id
                    });
                    let transform = Transform2D::new(matrix)
                        .map_err(|e| FreezeError::Invalid(e.to_string()))?;
                    vec![Content::Bitmap(BitmapInstance::new(
                        InstanceId::new(),
                        id,
                        transform,
                    ))]
                }
            };
            if elements.len() > MAX_ELEMENTS {
                return Err(FreezeError::TooManyShapes { frame: start + 1 });
            }
            let frozen = if index == 0 {
                Frozen::first(vec![job.span.clone()], job.pixels)
                    .map_err(|e| FreezeError::Invalid(e.to_string()))?
            } else {
                Frozen::later(job.pixels)
            };
            let mut elements = elements.into_iter();
            let first = elements.next().unwrap_or(Content::Empty);
            let span = FrameSpan::new(start, step.frames, first)
                .with_extras(elements.collect())
                .map_err(|e| FreezeError::Invalid(e.to_string()))?
                .with_mark(job.span.mark())
                .with_frozen(Some(frozen));
            commands.push(Command::InsertSpan {
                scene,
                layer: job.layer,
                span,
            });
            start = start.saturating_add(step.frames.get());
        }
    }
    Ok(commands)
}

#[cfg(test)]
mod tests;
