//! The handles of the Subselection tool: on a curved stretch of outline, the two control points
//! that bend it, shown at the points they leave from and dragged to reshape the curve. Where a
//! point is smooth (its two handles in one line), dragging one handle turns the other with it,
//! so the point stays smooth; Alt breaks it into a corner.

use emath::Pos2;
use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{Content, Document, PathSegment, Shape};
use glamx::DVec2;

use crate::common::*;

/// Which control point of a curve: the one leaving its start, or the one arriving at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// The first control point, which belongs to the point the curve starts from.
    Out,
    /// The second control point, which belongs to the point the curve ends at.
    In,
}

/// A handle shown on the stage: the curve (its segment), which of its control points, where the
/// handle is and the point it is drawn from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub segment: usize,
    pub grip: Grip,
    pub at: Pos2,
    pub anchor: Pos2,
}

fn pos(p: DocumentPoint) -> Pos2 {
    let v = p.as_vec();
    Pos2::new(v.x as f32, v.y as f32)
}

/// Where the segment ends, if it ends at a point.
fn end_of(segment: &PathSegment) -> Option<DocumentPoint> {
    match segment {
        PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => Some(*p),
        PathSegment::Close => None,
    }
}

/// The handles of the curves on either side of the point ending `anchor` (a segment index, as
/// [`super::anchors`] gives them).
pub fn handles_at(shape: &Shape, anchor: usize) -> Vec<Handle> {
    let path = shape.path();
    let mut out = Vec::new();
    if let (Some(PathSegment::CubicTo(_, c2, p)), true) = (path.get(anchor), anchor > 0) {
        out.push(Handle {
            segment: anchor,
            grip: Grip::In,
            at: pos(*c2),
            anchor: pos(*p),
        });
    }
    if let (Some(PathSegment::CubicTo(c1, _, _)), Some(start)) =
        (path.get(anchor + 1), path.get(anchor).and_then(end_of))
    {
        out.push(Handle {
            segment: anchor + 1,
            grip: Grip::Out,
            at: pos(*c1),
            anchor: pos(start),
        });
    }
    out
}

/// Moves a handle of the curve `segment` to `to`. Unless `corner`, the handle on the other side
/// of the same point turns to stay in line with it when it was in line before, keeping its
/// length. `None` when the span is not a shape, the segment is not a curve, or the point is not
/// finite.
pub fn move_handle(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    segment: usize,
    grip: Grip,
    to: DVec2,
    corner: bool,
) -> Option<Vec<Command>> {
    let span = find_span(document, scene, at)?;
    let Some(Content::Shape(shape)) = span.element(at.element) else {
        return None;
    };
    let mut path = shape.path().to_vec();
    let PathSegment::CubicTo(c1, c2, end) = *path.get(segment)? else {
        return None;
    };
    let to_point = DocumentPoint::new(to.x, to.y).ok()?;
    // The point the handle belongs to, the handle as it was, and the one across the point.
    let (anchor, before, across) = match grip {
        Grip::In => {
            path[segment] = PathSegment::CubicTo(c1, to_point, end);
            (end, c2, (segment + 1, Grip::Out))
        }
        Grip::Out => {
            let start = segment
                .checked_sub(1)
                .and_then(|s| path.get(s))
                .and_then(end_of)?;
            path[segment] = PathSegment::CubicTo(to_point, c2, end);
            (start, c1, (segment.wrapping_sub(1), Grip::In))
        }
    };
    if !corner && let Some(turned) = turned_across(&path, across, anchor, before, to) {
        path[across.0] = turned;
    }
    if path == shape.path() {
        return None;
    }
    let moved = Shape::new(shape.id(), path, shape.fill())
        .ok()?
        .painted_like(shape);
    replace_element(document, scene, at, Content::Shape(moved))
}

/// The curve `across` with its handle at `anchor` turned to point away from `to`, when it was in
/// line with `before` (the moved handle as it was); `None` when there is no such handle or the
/// point was a corner.
fn turned_across(
    path: &[PathSegment],
    across: (usize, Grip),
    anchor: DocumentPoint,
    before: DocumentPoint,
    to: DVec2,
) -> Option<PathSegment> {
    let (index, grip) = across;
    let PathSegment::CubicTo(c1, c2, end) = *path.get(index)? else {
        return None;
    };
    let other = match grip {
        Grip::Out => c1,
        Grip::In => c2,
    };
    let a = anchor.as_vec();
    let (was, other_v) = (before.as_vec() - a, other.as_vec() - a);
    let length = other_v.length();
    if was.length() < 1e-9 || length < 1e-9 || to.distance(a) < 1e-9 {
        return None;
    }
    // In line, pointing opposite ways: a smooth point.
    let smooth = was.normalize().dot(other_v.normalize()) < -0.999;
    if !smooth {
        return None;
    }
    let away = a - (to - a).normalize() * length;
    let turned = DocumentPoint::new(away.x, away.y).ok()?;
    Some(match grip {
        Grip::Out => PathSegment::CubicTo(turned, c2, end),
        Grip::In => PathSegment::CubicTo(c1, turned, end),
    })
}
