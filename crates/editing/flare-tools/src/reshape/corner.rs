//! The geometry of an outline's corners: which of its points are corners, as Animate's Selection
//! tool sees them, and moving a set of points together.
//!
//! A corner is where a line ends, or where the outline turns sharply at a point. A point the
//! outline runs smoothly through (along a curve, or one of the many points of a pencil line) is not
//! one: pressing near it bends the line instead, as in Animate.

use flare_document::{PathSegment, Shape};
use glamx::DVec2;

use crate::common::path_edit::{SAME, point, pos};

/// The cosine of the smallest turn that makes a point a corner (20 degrees). Less than that, and
/// the line reads as running on through the point.
const CORNER_TURN_COS: f64 = 0.939_692_620_785_908_4;

/// One subpath's points: the index of each segment that ends at one, and where.
struct Subpath {
    anchors: Vec<(usize, DVec2)>,
    closed: bool,
}

fn subpaths(path: &[PathSegment]) -> Vec<Subpath> {
    let mut out: Vec<Subpath> = Vec::new();
    for (index, segment) in path.iter().enumerate() {
        match *segment {
            PathSegment::MoveTo(p) => out.push(Subpath {
                anchors: vec![(index, pos(p))],
                closed: false,
            }),
            PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                if let Some(current) = out.last_mut().filter(|s| !s.closed) {
                    current.anchors.push((index, pos(p)));
                }
            }
            PathSegment::Close => {
                if let Some(current) = out.last_mut() {
                    current.closed = true;
                }
            }
        }
    }
    out
}

/// The first direction of `v` that is not nothing.
fn direction(candidates: &[DVec2]) -> Option<DVec2> {
    candidates
        .iter()
        .find(|v| v.length() > SAME)
        .map(|v| v.normalize())
}

/// The way the outline arrives at the point the segment at `index` ends at, from `from`.
fn arriving(path: &[PathSegment], index: usize, from: DVec2) -> Option<DVec2> {
    match *path.get(index)? {
        PathSegment::LineTo(p) => direction(&[pos(p) - from]),
        PathSegment::CubicTo(c1, c2, p) => {
            direction(&[pos(p) - pos(c2), pos(p) - pos(c1), pos(p) - from])
        }
        PathSegment::MoveTo(_) | PathSegment::Close => None,
    }
}

/// The way the outline leaves `at` along the segment at `index`.
fn leaving(path: &[PathSegment], index: usize, at: DVec2) -> Option<DVec2> {
    match *path.get(index)? {
        PathSegment::LineTo(p) => direction(&[pos(p) - at]),
        PathSegment::CubicTo(c1, c2, p) => direction(&[pos(c1) - at, pos(c2) - at, pos(p) - at]),
        PathSegment::MoveTo(_) | PathSegment::Close => None,
    }
}

/// Whether the outline turns at a point it arrives at along `into` and leaves along `out`. A
/// point the outline only arrives at or only leaves (the end of a line) is a corner.
fn turns(into: Option<DVec2>, out: Option<DVec2>) -> bool {
    match (into, out) {
        (Some(a), Some(b)) => a.dot(b) < CORNER_TURN_COS,
        _ => true,
    }
}

/// The corners of `path`: the index of the segment that ends at each, and where it is.
pub(super) fn corners(path: &[PathSegment]) -> Vec<(usize, DVec2)> {
    let mut out = Vec::new();
    for sub in subpaths(path) {
        let n = sub.anchors.len();
        if n < 2 {
            continue;
        }
        let (start, last) = (sub.anchors[0].1, sub.anchors[n - 1].1);
        // A closed outline whose last point is its first has no closing edge to speak of: the
        // first point is arrived at along the last segment.
        let returns = sub.closed && (last - start).length() <= SAME;
        for k in 0..n {
            let (index, at) = sub.anchors[k];
            let into = if k > 0 {
                arriving(path, index, sub.anchors[k - 1].1)
            } else if returns {
                arriving(path, sub.anchors[n - 1].0, sub.anchors[n - 2].1)
            } else if sub.closed {
                direction(&[start - last])
            } else {
                None
            };
            let out_dir = if k + 1 < n {
                leaving(path, sub.anchors[k + 1].0, at)
            } else if returns {
                leaving(path, sub.anchors[1].0, start)
            } else if sub.closed {
                direction(&[start - last])
            } else {
                None
            };
            if turns(into, out_dir) {
                out.push((index, at));
            }
        }
    }
    out
}

/// Whether `at` is within `reach` of the box round every point and handle of `path`. A curve lies
/// inside its handles, so a shape that fails this has no edge or corner in reach; the pointer
/// asks on every move, and most shapes are passed over by this alone.
pub(super) fn within_reach(path: &[PathSegment], at: DVec2, reach: f64) -> bool {
    let (mut min, mut max) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    let mut take = |p: flare_core::DocumentPoint| {
        let p = pos(p);
        min = min.min(p);
        max = max.max(p);
    };
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => take(p),
            PathSegment::CubicTo(c1, c2, p) => {
                take(c1);
                take(c2);
                take(p);
            }
            PathSegment::Close => {}
        }
    }
    at.x >= min.x - reach && at.x <= max.x + reach && at.y >= min.y - reach && at.y <= max.y + reach
}

/// Every point of `path` (where each segment other than a closing one ends), with its segment.
pub(super) fn points(path: &[PathSegment]) -> impl Iterator<Item = (usize, DVec2)> + '_ {
    path.iter()
        .enumerate()
        .filter_map(|(index, segment)| match *segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                Some((index, pos(p)))
            }
            PathSegment::Close => None,
        })
}

/// `shape` with the points ending the segments in `segments` moved by `offset`. A curve's handle
/// at a moved point moves with it, so the curve keeps its shape there; the rest of the outline
/// stays. The shape keeps its identity and paint. `None` when no listed segment is a point, the
/// move is nothing, or the result is not a valid shape.
pub(super) fn move_points(shape: &Shape, segments: &[usize], offset: DVec2) -> Option<Shape> {
    if !offset.is_finite() || offset.length() <= SAME {
        return None;
    }
    let shift = |p| point(pos(p) + offset);
    let mut path = shape.path().to_vec();
    let mut moved = false;
    for &index in segments {
        let Some(segment) = path.get(index).copied() else {
            continue;
        };
        path[index] = match segment {
            PathSegment::MoveTo(p) => PathSegment::MoveTo(shift(p)?),
            PathSegment::LineTo(p) => PathSegment::LineTo(shift(p)?),
            PathSegment::CubicTo(c1, c2, p) => PathSegment::CubicTo(c1, shift(c2)?, shift(p)?),
            PathSegment::Close => continue,
        };
        // The next segment's first handle belongs to this point; a listed point moves only its
        // own handles, so no handle moves twice.
        if let Some(PathSegment::CubicTo(c1, c2, p)) = path.get(index + 1).copied() {
            path[index + 1] = PathSegment::CubicTo(shift(c1)?, c2, p);
        }
        moved = true;
    }
    if !moved {
        return None;
    }
    Shape::new(shape.id(), path, shape.fill())
        .ok()
        .map(|s| s.painted_like(shape))
}
