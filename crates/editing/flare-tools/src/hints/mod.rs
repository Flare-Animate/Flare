//! Shape hints' edits (Animate's shape hints): the points that steer a shape tween's morph. A hint
//! sits on the start keyframe's outline and the point on the end keyframe's outline it becomes.
//! The model and the morph are in `flare_document` and `flare_eval`; this module turns a frame and
//! a gesture into the command batch that makes the edit, so the stage, the command line and the
//! MCP server make the same change. A batch is one undo step, and a refused one changes nothing.
//!
//! Which tween a frame edits follows the stage: a frame inside a shape tween is its start side,
//! and the first frame of the keyframe a shape tween ends on is its end side.

#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::{DocumentPoint, LayerId, SceneId};
use flare_document::{
    Content, Document, FrameSpan, Layer, MAX_SHAPE_HINTS, Shape, ShapeHint, Tween, hint_letter,
};
use flare_eval::{HINT_TOLERANCE, nearest_outline_point};
use glamx::DVec2;

use crate::common::scene_timeline;

/// Which keyframe of a shape tween a hint point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintSide {
    /// The keyframe that starts the shape tween.
    Start,
    /// The keyframe the shape tween ends on.
    End,
}

/// Why a shape hint edit is refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HintToolError {
    #[error("select a frame of a shape tween, or the keyframe a shape tween ends on")]
    NoShapeTween,
    #[error("the layer is locked")]
    Locked,
    #[error("there is no such layer")]
    NoSuchLayer,
    #[error("a shape tween holds at most {MAX_SHAPE_HINTS} shape hints")]
    Full,
    #[error("there is no shape hint {0}")]
    NoSuchHint(char),
    #[error("the keyframe has no shape to put a hint on")]
    NoShape,
}

/// The shape tween a frame edits: the keyframe that starts it, and the side the frame is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HintTween {
    pub start: u32,
    pub side: HintSide,
}

/// One hint as the stage and the command line read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HintView {
    pub letter: char,
    pub start: DVec2,
    pub end: DVec2,
    /// Whether the start point lies on the start shape's outline.
    pub start_placed: bool,
    /// Whether the end point lies on the end shape's outline.
    pub end_placed: bool,
}

/// The shape hints of the tween a frame edits.
#[derive(Debug, Clone, PartialEq)]
pub struct HintsView {
    pub tween: HintTween,
    pub hints: Vec<HintView>,
}

fn layer_in(document: &Document, scene: SceneId, layer: LayerId) -> Option<&Layer> {
    scene_timeline(document, scene)?
        .layers()
        .iter()
        .find(|l| l.id() == layer)
}

fn shape_of(span: &FrameSpan) -> Option<&Shape> {
    match span.content() {
        Content::Shape(shape) => Some(shape),
        _ => None,
    }
}

/// The start span of a tween and the span it ends on (the keyframe after).
fn pair(layer: &Layer, start: u32) -> Option<(&FrameSpan, Option<&FrameSpan>)> {
    let first = layer.span_at_start(u64::from(start))?;
    Some((first, layer.span_at_start(first.end())))
}

/// Which shape tween a frame of `layer` edits, or `None` when the frame is in none.
pub fn tween_at(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Option<HintTween> {
    let layer = layer_in(document, scene, layer)?;
    if let Some(span) = layer.span_at(frame)
        && span.tween() == Tween::Shape
    {
        return Some(HintTween {
            start: span.start(),
            side: HintSide::Start,
        });
    }
    let before = layer.spans().iter().find(|s| s.end() == u64::from(frame))?;
    (before.tween() == Tween::Shape).then_some(HintTween {
        start: before.start(),
        side: HintSide::End,
    })
}

/// The shape on a side of a tween: its start keyframe's, or the keyframe it ends on.
fn side_shape(layer: &Layer, tween: HintTween, side: HintSide) -> Option<&Shape> {
    let (first, next) = pair(layer, tween.start)?;
    match side {
        HintSide::Start => shape_of(first),
        HintSide::End => shape_of(next?),
    }
}

/// The centre of a shape's points' bounds: where a new hint is first put.
fn centre(shape: &Shape) -> DVec2 {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for segment in shape.path() {
        for p in segment_points(segment) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo.is_finite() && hi.is_finite() {
        (lo + hi) * 0.5
    } else {
        DVec2::ZERO
    }
}

fn segment_points(segment: &flare_document::PathSegment) -> Vec<DVec2> {
    use flare_document::PathSegment::{Close, CubicTo, LineTo, MoveTo};
    match segment {
        MoveTo(p) | LineTo(p) => vec![p.as_vec()],
        CubicTo(a, b, c) => vec![a.as_vec(), b.as_vec(), c.as_vec()],
        Close => Vec::new(),
    }
}

fn point(v: DVec2) -> Result<DocumentPoint, HintToolError> {
    DocumentPoint::new(v.x, v.y).map_err(|_| HintToolError::NoShape)
}

/// The hints of the tween a frame edits, each with whether its points are placed. `None` when the
/// frame is in no shape tween.
pub fn view(document: &Document, scene: SceneId, layer: LayerId, frame: u32) -> Option<HintsView> {
    let tween = tween_at(document, scene, layer, frame)?;
    let layer_ref = layer_in(document, scene, layer)?;
    let (first, _) = pair(layer_ref, tween.start)?;
    let from = shape_of(first)?;
    let to = side_shape(layer_ref, tween, HintSide::End);
    let placed = |shape: &Shape, p: DVec2| {
        nearest_outline_point(shape, p).is_some_and(|(_, d)| d <= HINT_TOLERANCE)
    };
    let hints = first
        .hints()
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let (start, end) = (h.start().as_vec(), h.end().as_vec());
            HintView {
                letter: hint_letter(i),
                start,
                end,
                start_placed: placed(from, start),
                end_placed: to.is_some_and(|t| placed(t, end)),
            }
        })
        .collect();
    Some(HintsView { tween, hints })
}

/// Shared checks and the batch every edit ends with: the tween the frame names, its start span
/// and its current hints, and the change that makes the new list.
fn edit(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
    change: impl FnOnce(Vec<ShapeHint>, &Shape, Option<&Shape>) -> Result<Vec<ShapeHint>, HintToolError>,
) -> Result<Vec<Command>, HintToolError> {
    let layer_ref = layer_in(document, scene, layer).ok_or(HintToolError::NoSuchLayer)?;
    if layer_ref.is_locked() {
        return Err(HintToolError::Locked);
    }
    let tween = tween_at(document, scene, layer, frame).ok_or(HintToolError::NoShapeTween)?;
    let (first, _) = pair(layer_ref, tween.start).ok_or(HintToolError::NoShapeTween)?;
    let from = shape_of(first).ok_or(HintToolError::NoShape)?;
    let to = side_shape(layer_ref, tween, HintSide::End);
    let hints = change(first.hints().to_vec(), from, to)?;
    Ok(vec![Command::SetShapeHints {
        scene,
        layer,
        start: tween.start,
        hints,
    }])
}

/// The batch that adds a hint at the centre of both shapes: unplaced until it is dragged onto an
/// edge. Refused past the last letter.
pub fn add(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Result<Vec<Command>, HintToolError> {
    edit(document, scene, layer, frame, |mut hints, from, to| {
        if hints.len() >= MAX_SHAPE_HINTS {
            return Err(HintToolError::Full);
        }
        let to = to.ok_or(HintToolError::NoShape)?;
        hints.push(ShapeHint::new(point(centre(from))?, point(centre(to))?));
        Ok(hints)
    })
}

/// The batch that moves one end of hint `index` to `to`, snapped to the nearest point on that
/// keyframe's outline. The other end stays where it is.
pub fn move_hint(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
    index: usize,
    side: HintSide,
    to: DVec2,
) -> Result<Vec<Command>, HintToolError> {
    edit(
        document,
        scene,
        layer,
        frame,
        |mut hints, from, end_shape| {
            let shape = match side {
                HintSide::Start => from,
                HintSide::End => end_shape.ok_or(HintToolError::NoShape)?,
            };
            let (snapped, _) = nearest_outline_point(shape, to).ok_or(HintToolError::NoShape)?;
            let slot = hints
                .get_mut(index)
                .ok_or(HintToolError::NoSuchHint(hint_letter(index)))?;
            *slot = match side {
                HintSide::Start => slot.with_start(point(snapped)?),
                HintSide::End => slot.with_end(point(snapped)?),
            };
            Ok(hints)
        },
    )
}

/// The batch that takes hint `index` away; the later letters move down one.
pub fn remove(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
    index: usize,
) -> Result<Vec<Command>, HintToolError> {
    edit(document, scene, layer, frame, |mut hints, _, _| {
        if index >= hints.len() {
            return Err(HintToolError::NoSuchHint(hint_letter(index)));
        }
        hints.remove(index);
        Ok(hints)
    })
}

/// The batch that takes every hint of the tween away.
pub fn clear(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Result<Vec<Command>, HintToolError> {
    edit(document, scene, layer, frame, |_, _, _| Ok(Vec::new()))
}
