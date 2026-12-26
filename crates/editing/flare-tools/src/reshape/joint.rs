//! Dragging a corner of merged drawing with the Selection tool, as Animate does: take hold of the
//! end of a line, or a point where an outline turns, and it goes where the pointer goes. Every
//! merged line in the same keyframe that meets it there goes too, so lines drawn end to end (the
//! limbs of a stick figure) stay joined while they are posed.

use flare_commands::Command;
use flare_core::{LayerId, SceneId};
use flare_document::{Content, Document, FrameSpan};
use glamx::DVec2;

use super::corner::{corners, move_points, points, within_reach};
use super::{ReshapeError, clamp_tolerance};
use crate::common::{SpanRef, find_span, replace_span, scene_timeline};

/// Two points this near each other are one joint: lines drawn to meet there move together.
pub const JOIN: f64 = 0.05;

/// The most points one joint moves. A keyframe made to pile more onto one spot is refused.
pub const MAX_JOINED: usize = 4096;

/// A corner taken hold of, with every merged point joined to it.
#[derive(Debug, Clone, PartialEq)]
pub struct CornerGrab {
    /// The keyframe the corner is in (its `element` is the shape the corner was found on).
    pub at: SpanRef,
    /// The corner itself.
    pub point: DVec2,
    /// Every point that moves with it: the element of the keyframe and the segment ending there.
    /// The corner found is first.
    pub joined: Vec<(usize, usize)>,
}

/// The merged shapes of the keyframe at `frame` on each layer `layer` allows (one, or every
/// unlocked, visible layer, topmost first), with where each is.
fn merged_shapes(
    document: &Document,
    scene: SceneId,
    frame: u32,
    layer: Option<LayerId>,
) -> impl Iterator<Item = (SpanRef, &flare_document::Shape)> {
    scene_timeline(document, scene)
        .into_iter()
        .flat_map(|timeline| timeline.layers().iter())
        .filter(move |l| !l.is_locked() && l.is_visible() && layer.is_none_or(|id| l.id() == id))
        .filter_map(move |l| l.span_at(frame).map(|span| (l.id(), span)))
        .flat_map(|(layer, span)| {
            span.elements()
                .enumerate()
                .filter_map(move |(element, content)| match content {
                    Content::Shape(shape) if shape.is_merged() => Some((
                        SpanRef {
                            layer,
                            start: span.start(),
                            element,
                        },
                        shape,
                    )),
                    _ => None,
                })
        })
}

/// The nearest corner of merged drawing to `at` within `tolerance` among the shapes at `frame`,
/// on `layer` alone or on every unlocked, visible layer (the topmost layer wins a tie), with the
/// points joined to it.
pub fn corner_at(
    document: &Document,
    scene: SceneId,
    frame: u32,
    layer: Option<LayerId>,
    at: DVec2,
    tolerance: f64,
) -> Option<CornerGrab> {
    if !at.is_finite() {
        return None;
    }
    let tolerance = clamp_tolerance(tolerance);
    let mut best: Option<(f64, SpanRef, usize, DVec2)> = None;
    for (place, shape) in merged_shapes(document, scene, frame, layer) {
        if !within_reach(shape.path(), at, tolerance) {
            continue;
        }
        for (segment, corner) in corners(shape.path()) {
            let distance = (corner - at).length();
            if distance <= tolerance && best.as_ref().is_none_or(|(d, ..)| distance < *d) {
                best = Some((distance, place, segment, corner));
            }
        }
    }
    let (_, place, segment, point) = best?;
    let span = find_span(document, scene, place)?;
    let mut joined = vec![(place.element, segment)];
    for (element, content) in span.elements().enumerate() {
        let Content::Shape(shape) = content else {
            continue;
        };
        if !shape.is_merged() {
            continue;
        }
        for (other, p) in points(shape.path()) {
            if (element, other) != (place.element, segment) && (p - point).length() <= JOIN {
                joined.push((element, other));
                if joined.len() > MAX_JOINED {
                    // Kept one past the bound, so the move can say it was too many.
                    return Some(CornerGrab {
                        at: place,
                        point,
                        joined,
                    });
                }
            }
        }
    }
    Some(CornerGrab {
        at: place,
        point,
        joined,
    })
}

/// The commands that move the corner `grab` took hold of, and every point joined to it, to `to`:
/// one batch, one undo step.
pub fn move_corner(
    document: &Document,
    scene: SceneId,
    grab: &CornerGrab,
    to: DVec2,
) -> Result<Vec<Command>, ReshapeError> {
    if !(to.is_finite() && grab.point.is_finite()) {
        return Err(ReshapeError::NotFinite);
    }
    if grab.joined.len() > MAX_JOINED {
        return Err(ReshapeError::Refused);
    }
    let span = find_span(document, scene, grab.at).ok_or(ReshapeError::Refused)?;
    let moved = moved_span(span, &grab.joined, to - grab.point).ok_or(ReshapeError::Refused)?;
    Ok(replace_span(scene, grab.at, moved))
}

/// `span` with the listed points of its merged shapes moved by `offset`.
fn moved_span(span: &FrameSpan, joined: &[(usize, usize)], offset: DVec2) -> Option<FrameSpan> {
    let mut elements: Vec<Content> = span.elements().cloned().collect();
    let mut touched: Vec<usize> = joined.iter().map(|&(element, _)| element).collect();
    touched.sort_unstable();
    touched.dedup();
    for element in touched {
        let segments: Vec<usize> = joined
            .iter()
            .filter(|&&(e, _)| e == element)
            .map(|&(_, segment)| segment)
            .collect();
        let Some(Content::Shape(shape)) = elements.get(element) else {
            return None;
        };
        if !shape.is_merged() {
            return None;
        }
        let moved = move_points(shape, &segments, offset)?;
        elements[element] = Content::Shape(moved);
    }
    span.with_elements(elements).ok().flatten()
}

/// Finds the corner near `from` and moves it, and what is joined to it, to `to`, for a caller
/// that has no drag to hold the grab across (the command line and the MCP server).
pub fn move_corner_near(
    document: &Document,
    scene: SceneId,
    frame: u32,
    layer: Option<LayerId>,
    from: DVec2,
    to: DVec2,
    tolerance: f64,
) -> Result<(CornerGrab, Vec<Command>), ReshapeError> {
    if !(from.is_finite() && to.is_finite()) {
        return Err(ReshapeError::NotFinite);
    }
    let tolerance = clamp_tolerance(tolerance);
    let grab = corner_at(document, scene, frame, layer, from, tolerance).ok_or(
        ReshapeError::NoCorner {
            x: from.x,
            y: from.y,
            tolerance,
        },
    )?;
    let commands = move_corner(document, scene, &grab, to)?;
    Ok((grab, commands))
}

/// The nearest point of merged drawing on `layer` at `frame` to `at`, within `tolerance`: where
/// a line drawn from or to `at` should start or end so that it joins what is there, as Animate's
/// Snap to Objects joins lines.
pub fn joint_near(
    document: &Document,
    scene: SceneId,
    frame: u32,
    layer: LayerId,
    at: DVec2,
    tolerance: f64,
) -> Option<DVec2> {
    if !at.is_finite() {
        return None;
    }
    let tolerance = clamp_tolerance(tolerance);
    merged_shapes(document, scene, frame, Some(layer))
        .filter(|(_, shape)| within_reach(shape.path(), at, tolerance))
        .flat_map(|(_, shape)| points(shape.path()))
        .map(|(_, p)| ((p - at).length(), p))
        .filter(|(d, _)| *d <= tolerance)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

/// Snap a nudged stroke endpoint to another stroke on its keyframe. Compare
/// both positions so a key moving away from a joint can always detach it.
pub fn nudge_snap(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    segment: usize,
    to: DVec2,
    tolerance: f64,
) -> Option<DVec2> {
    let Content::Shape(source) = super::find_element(document, scene, at)? else {
        return None;
    };
    if !to.is_finite()
        || !source.is_merged()
        || source.stroke().is_none()
        || (segment != 0 && segment.checked_add(1)? != source.path().len())
    {
        return None;
    }
    let (_, from) = points(source.path()).find(|(i, _)| *i == segment)?;
    let radius = clamp_tolerance(tolerance);
    merged_shapes(document, scene, at.start, Some(at.layer))
        .filter(|(other, s)| {
            *other != at && s.stroke().is_some() && within_reach(s.path(), to, radius)
        })
        .filter_map(|(_, s)| {
            let (distance, _, _, point) = super::bend::nearest_edge(s.path(), to)?;
            if distance > radius || super::bend::nearest_edge(s.path(), from)?.0 <= distance {
                return None;
            }
            Some((distance, point))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}
