//! Pasting into a run of frames: what was copied goes onto every frame from `from` to `to` of a
//! layer, each copy where the original was on the stage, so a line copied on one frame stays put
//! across all of them.
//!
//! Each frame of the run shows the paste, and no frame before it does. A keyframe that starts in
//! the run takes one copy, shown on every frame it holds, past the run's end too: changing a
//! keyframe changes all its frames, as drawing on it does, and the frames after it are not turned
//! into keyframes of their own. A keyframe held from before the run is split at the run's first
//! frame, as drawing on a held frame starts a keyframe there, so the frames before keep showing
//! what they showed without the paste. Frames of the run with no keyframe get a blank one, which
//! the paste then fills.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{LayerId, SceneId};
use flare_document::{Content, Document, FrameSpan, Layer, Tween};
use glamx::{DAffine2, DVec2};

use super::{ClipItem, PasteRefusal};
use crate::common::{fresh_content, scene_timeline};
use crate::drawing::{DrawPlan, DrawRefusal, Target, place_contents};

/// The most frames one paste goes onto, so one keystroke cannot build an unbounded batch.
pub const MAX_PASTE_FRAMES: u32 = 2000;

/// The commands that paste `items` onto every frame from `from` to `to` (both included) of the
/// layer `target` names, moved by `delta` stage units, as one batch: each frame shows a copy with
/// identities of its own, in the place it was copied from when `delta` is zero. A keyframe held
/// from before the run is split at its first frame; one that runs past its end is not split, so
/// its later frames show the paste too. Frames with no keyframe get one. Which layer, and when it
/// is refused, is the drawing's rule (a layer named `new_layer` is made when there is none to draw
/// on); a keyframe split at the start of the run must not hold a tween, a camera or bones.
/// `placed` names every copy, first frame first.
#[allow(clippy::too_many_arguments)]
pub fn paste_into_frames(
    document: &Document,
    scene: SceneId,
    target: Target,
    items: &[ClipItem],
    (from, to): (u32, u32),
    delta: DVec2,
    new_layer: &str,
) -> Result<DrawPlan, PasteRefusal> {
    if to < from || to - from >= MAX_PASTE_FRAMES {
        return Err(PasteRefusal::TooManyFrames);
    }
    for item in items {
        if let Content::Instance(instance) = &item.content
            && document.symbol(instance.symbol()).is_none()
        {
            return Err(PasteRefusal::MissingSymbol);
        }
    }
    let refused = |r| PasteRefusal::Layer(r);
    let timeline = scene_timeline(document, scene).ok_or(refused(DrawRefusal::NoSuchScene))?;
    let layers = timeline.layers();
    let found = match target {
        Target::Layer(id) => Some(
            layers
                .iter()
                .find(|l| l.id() == id)
                .ok_or(refused(DrawRefusal::NoSuchLayer))?,
        ),
        Target::Default => layers.iter().find(|l| !l.is_folder() && !l.is_camera()),
    };
    let mut commands = Vec::new();
    let layer_id = match found {
        Some(layer) => {
            let spans = runs_apart(layer.spans(), from, to)?;
            commands.extend(replace_all(scene, layer, spans));
            layer.id()
        }
        None => {
            let id = LayerId::new();
            let spans = runs_apart(&[], from, to)?;
            let layer =
                Layer::new(id, new_layer, spans).map_err(|_| refused(DrawRefusal::TooMany))?;
            commands.push(Command::AddLayer { scene, layer });
            id
        }
    };
    // The paste goes into each keyframe of the run as laid out above; each touches only its own.
    let laid_out = flare_commands::apply_all(document, commands.iter().cloned())
        .map_err(|_| refused(DrawRefusal::TooMany))?;
    let laid_out = laid_out.as_ref().unwrap_or(document);
    let starts: Vec<u32> = scene_timeline(laid_out, scene)
        .and_then(|t| t.layers().iter().find(|l| l.id() == layer_id))
        .map(|l| {
            l.spans()
                .iter()
                .map(FrameSpan::start)
                .filter(|s| (from..=to).contains(s))
                .collect()
        })
        .unwrap_or_default();
    let mut placed = Vec::new();
    for start in starts {
        let contents = items
            .iter()
            .map(|item| fresh_content(&item.content, DAffine2::from_translation(delta)))
            .collect::<Option<Vec<_>>>()
            .ok_or(PasteRefusal::Unplaceable)?;
        let plan = place_contents(
            laid_out,
            scene,
            Target::Layer(layer_id),
            start,
            None,
            contents,
            new_layer,
        )
        .map_err(refused)?;
        commands.extend(plan.commands);
        placed.extend(plan.placed);
    }
    Ok(DrawPlan {
        commands,
        layer: layer_id,
        placed,
    })
}

/// What Copy takes from frame `frame` of `layer`: everything on the keyframe that shows it,
/// bottom first, as selecting all of it on the stage and copying does. Empty when it shows
/// nothing, or there is no such layer.
pub fn copy_frame(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Vec<ClipItem> {
    let span = scene_timeline(document, scene)
        .and_then(|t| t.layers().iter().find(|l| l.id() == layer))
        .and_then(|l| l.span_at(frame));
    let Some(span) = span else {
        return Vec::new();
    };
    (0..span.element_count())
        .filter_map(|element| {
            let at = crate::common::SpanRef {
                layer,
                start: span.start(),
                element,
            };
            super::copy_span(document, scene, at)
        })
        .collect()
}

/// `spans` with the keyframe that runs across `from` split there, and blank keyframes on the
/// frames of `from..=to` no keyframe holds, so every frame of the run is shown by a keyframe that
/// starts in it. A keyframe running past `to` keeps its length: splitting it there would turn the
/// frames after the run into a keyframe of their own.
fn runs_apart(spans: &[FrameSpan], from: u32, to: u32) -> Result<Vec<FrameSpan>, PasteRefusal> {
    let (start, stop) = (u64::from(from), u64::from(to) + 1);
    let mut out = Vec::with_capacity(spans.len() + 3);
    let mut covered = Vec::new();
    for span in spans {
        let (a, b) = (u64::from(span.start()), span.end());
        if b <= start || a >= stop {
            out.push(span.clone());
            continue;
        }
        let (lo, hi) = (a.max(start), b.min(stop));
        covered.push((lo, hi));
        if a >= start {
            out.push(span.clone());
            continue;
        }
        let splittable = span.tween() == Tween::None
            && span
                .elements()
                .all(|e| !matches!(e, Content::Camera(_) | Content::Armature(_)));
        if !splittable {
            return Err(PasteRefusal::Layer(DrawRefusal::Held));
        }
        // The frames before keep the identities; the new keyframe from `from` holds copies.
        out.push(part(span, a, start, false)?);
        out.push(part(span, start, b, true)?);
    }
    covered.sort_unstable();
    let mut at = start;
    for (lo, hi) in covered {
        if lo > at {
            out.push(blank(at, lo)?);
        }
        at = at.max(hi);
    }
    if at < stop {
        out.push(blank(at, stop)?);
    }
    out.sort_by_key(FrameSpan::start);
    Ok(out)
}

fn frames(a: u64, b: u64) -> Result<(u32, NonZeroU32), PasteRefusal> {
    let start = u32::try_from(a).map_err(|_| PasteRefusal::TooManyFrames)?;
    let length = u32::try_from(b - a)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or(PasteRefusal::TooManyFrames)?;
    Ok((start, length))
}

/// Frames `a..b` of `span`; with identities of their own when `copy`, as a new keyframe has.
fn part(span: &FrameSpan, a: u64, b: u64, copy: bool) -> Result<FrameSpan, PasteRefusal> {
    let (start, length) = frames(a, b)?;
    let retimed = span.retimed(start, length);
    if !copy {
        return Ok(retimed);
    }
    let copies = span
        .elements()
        .map(|e| match e {
            Content::Empty => Some(Content::Empty),
            other => fresh_content(other, DAffine2::IDENTITY),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(PasteRefusal::Unplaceable)?;
    retimed
        .with_elements(copies)
        .ok()
        .flatten()
        .map(|s| s.with_mark(None))
        .ok_or(PasteRefusal::Layer(DrawRefusal::TooMany))
}

fn blank(a: u64, b: u64) -> Result<FrameSpan, PasteRefusal> {
    let (start, length) = frames(a, b)?;
    Ok(FrameSpan::new(start, length, Content::Empty))
}

/// The commands that give `layer` the spans `new` in place of its own, removals first so every
/// step is valid; none when they are the same.
fn replace_all(scene: SceneId, layer: &Layer, new: Vec<FrameSpan>) -> Vec<Command> {
    if layer.spans() == new.as_slice() {
        return Vec::new();
    }
    let removals = layer.spans().iter().map(|old| Command::RemoveSpan {
        scene,
        layer: layer.id(),
        start: old.start(),
    });
    let inserts = new.into_iter().map(|span| Command::InsertSpan {
        scene,
        layer: layer.id(),
        span,
    });
    removals.chain(inserts).collect()
}

#[cfg(test)]
#[path = "paste_frames_tests.rs"]
mod tests;
