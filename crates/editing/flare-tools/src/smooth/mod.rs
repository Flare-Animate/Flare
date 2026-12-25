//! Modify > Shape > Smooth: the selected lines and fills lose their small bumps and come out as
//! few curves. A shaky hand-drawn circle of hundreds of points becomes a handful of Bézier
//! curves that still make the same circle; sharp corners stay sharp.

mod fit;

use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{Content, Document, PathSegment, Shape};
use glamx::DVec2;

use crate::common::cut::subpaths;
use crate::common::{SpanRef, each_element, find_element, replace_element};
use fit::{Cubic, direction, fit};

/// How far, as a share of the shape's size, the smoothed outline may stray from the drawn one,
/// and the bounds of that in document pixels: enough to iron out a shaky hand, not enough to
/// change the drawing's look or thin a line much.
const STRAY: f64 = 0.004;
const STRAY_MIN: f64 = 0.3;
const STRAY_MAX: f64 = 2.0;

/// How far apart, as a share of the shape's size, the outline is sampled before it is fitted.
const SPACING: f64 = 0.004;

/// Most points one outline is sampled into, so a huge drawing stays quick to smooth.
const MOST_POINTS: f64 = 4000.0;

/// Times the sampled outline is evened out before it is fitted.
const EVENING: usize = 8;

/// How sharply, in degrees, an outline must turn at a point for that point to stay a corner.
const CORNER_TURN: f64 = 70.0;

/// How many sampled points on each side a corner is measured across.
const CORNER_REACH: usize = 3;

/// `shape` smoothed: each part of its outline evened out and redrawn as the fewest curves that
/// stay close to it. `None` for text (break it apart first, as in Animate) or an outline that
/// would not be a valid path.
pub fn smoothed(shape: &Shape) -> Option<Shape> {
    if shape.text().is_some() {
        return None;
    }
    let parts = subpaths(shape.path());
    let size = parts
        .iter()
        .flat_map(|(c, _)| c.iter())
        .fold(None::<([f64; 2], [f64; 2])>, |b, p| {
            Some(b.map_or((*p, *p), |(lo, hi)| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            }))
        })
        .map(|(lo, hi)| (hi[0] - lo[0]).hypot(hi[1] - lo[1]))?;
    let tolerance = (size * STRAY).clamp(STRAY_MIN, STRAY_MAX);
    let mut path = Vec::new();
    for (contour, closed) in parts {
        // A part too small to soften (a dot, a sliver of two points) stays as it was, so the
        // rest of the shape is still smoothed.
        match refit(&contour, closed, size, tolerance).or_else(|| polyline(&contour, closed)) {
            Some(segments) => path.extend(segments),
            None => continue,
        }
    }
    Shape::new(shape.id(), path, shape.fill())
        .ok()
        .map(|s| s.painted_like(shape))
}

/// One part of an outline as few curves: sampled evenly, evened out except at its corners, and
/// fitted corner to corner. `None` for a part too small to fit.
fn refit(
    contour: &[[f64; 2]],
    closed: bool,
    size: f64,
    tolerance: f64,
) -> Option<Vec<PathSegment>> {
    let mut points: Vec<DVec2> = contour.iter().map(|p| DVec2::new(p[0], p[1])).collect();
    if closed && points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    let length: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()
        + if closed {
            points.last()?.distance(*points.first()?)
        } else {
            0.0
        };
    let step = (size * SPACING).max(length / MOST_POINTS).max(0.25);
    let points = sampled(&points, closed, step);
    if points.len() < if closed { 4 } else { 3 } {
        return None;
    }
    let corners = corners(&points, closed);
    let points = evened(&points, closed, &corners);
    let n = points.len();
    let tangent = |i: usize| -> Option<DVec2> {
        if closed {
            direction(points[(i + 1) % n] - points[(i + n - 1) % n])
        } else {
            direction(points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)])
        }
    };
    // The pieces fitted one by one: from corner to corner, or, for a loop without corners, its
    // two halves, which meet smoothly.
    let mut stops: Vec<usize> = corners
        .iter()
        .enumerate()
        .filter(|(_, c)| **c)
        .map(|(i, _)| i)
        .collect();
    if !closed {
        stops.retain(|&i| i != 0 && i != n - 1);
        stops.insert(0, 0);
        stops.push(n - 1);
    } else if stops.is_empty() {
        stops = vec![0, n / 2];
    } else if stops.len() == 1 {
        stops.push(stops[0] + n / 2);
    }
    let pieces = if closed { stops.len() } else { stops.len() - 1 };
    let start = points[stops[0] % n];
    let mut out = vec![PathSegment::MoveTo(point(start)?)];
    for k in 0..pieces {
        let (from, to) = (
            stops[k],
            if k + 1 < stops.len() {
                stops[k + 1]
            } else {
                stops[0] + n
            },
        );
        let to = if to <= from { to + n } else { to };
        let run: Vec<DVec2> = (from..=to).map(|i| points[i % n]).collect();
        let leave = if corners[from % n] || (!closed && from == 0) {
            direction(run[run.len().min(1 + CORNER_REACH) - 1] - run[0])
        } else {
            tangent(from % n)
        }?;
        let arrive = if corners[to % n] || (!closed && to == n - 1) {
            direction(run[run.len().saturating_sub(1 + CORNER_REACH)] - run[run.len() - 1])
        } else {
            tangent(to % n).map(|t| -t)
        }?;
        for Cubic { c1, c2, to } in fit(&run, leave, arrive, tolerance) {
            out.push(PathSegment::CubicTo(point(c1)?, point(c2)?, point(to)?));
        }
    }
    if closed {
        out.push(PathSegment::Close);
    }
    Some(out)
}

/// The outline through `points` walked again, with a point every `step` along it and every
/// original point that turns sharply kept, so corners stay where they were.
fn sampled(points: &[DVec2], closed: bool, step: f64) -> Vec<DVec2> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    let sides = if closed { n } else { n - 1 };
    let sharp = |i: usize| -> bool {
        if !closed && (i == 0 || i == n - 1) {
            return false;
        }
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        match (direction(b - a), direction(c - b)) {
            (Some(u), Some(v)) => u.dot(v) < CORNER_TURN.to_radians().cos(),
            _ => false,
        }
    };
    let mut out = vec![points[0]];
    let mut since = 0.0;
    for i in 0..sides {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let side = a.distance(b);
        let mut along = step - since;
        while along < side {
            out.push(a.lerp(b, along / side));
            along += step;
        }
        since = side - (along - step);
        let end = (i + 1) % n;
        let is_last = closed && end == 0;
        if !is_last && (sharp(end) || (!closed && end == n - 1)) {
            if out.last().is_some_and(|p| p.distance(b) < step * 0.5) {
                out.pop();
            }
            out.push(b);
            since = 0.0;
        }
    }
    if closed && out.len() > 1 && out.last().is_some_and(|p| p.distance(out[0]) < step * 0.5) {
        out.pop();
    }
    out
}

/// Which of `points` are corners: where the outline turns by more than [`CORNER_TURN`] across a
/// few points each way, the sharpest of a bend only. The ends of an open line are not corners.
fn corners(points: &[DVec2], closed: bool) -> Vec<bool> {
    let n = points.len();
    let turn = |i: usize| -> f64 {
        let reach = CORNER_REACH.min(n / 4).max(1);
        let (before, after) = if closed {
            (points[(i + n - reach) % n], points[(i + reach) % n])
        } else if i < reach || i + reach >= n {
            return 0.0;
        } else {
            (points[i - reach], points[i + reach])
        };
        match (direction(points[i] - before), direction(after - points[i])) {
            (Some(u), Some(v)) => u.dot(v).clamp(-1.0, 1.0).acos().to_degrees(),
            _ => 0.0,
        }
    };
    let turns: Vec<f64> = (0..n).map(turn).collect();
    let limit = CORNER_TURN;
    let mut out = vec![false; n];
    for i in 0..n {
        if turns[i] <= limit {
            continue;
        }
        let sharpest = (1..=CORNER_REACH).all(|d| {
            let (b, a) = if closed {
                ((i + n - d) % n, (i + d) % n)
            } else {
                (i.saturating_sub(d), (i + d).min(n - 1))
            };
            // Ties go to the earlier point, so a flat-topped bend gets one corner.
            turns[i] >= turns[a] && (turns[i] > turns[b] || b == i)
        });
        out[i] = sharpest;
    }
    out
}

/// Each point moved toward the middle of its neighbours, [`EVENING`] times over; corners and the ends of an
/// open line stay put. Irons out the shake of a hand without moving the drawing.
fn evened(points: &[DVec2], closed: bool, corners: &[bool]) -> Vec<DVec2> {
    let n = points.len();
    let mut now = points.to_vec();
    for _ in 0..EVENING {
        now = (0..n)
            .map(|i| {
                if corners[i] || (!closed && (i == 0 || i == n - 1)) {
                    return now[i];
                }
                let before = now[(i + n - 1) % n];
                let after = now[(i + 1) % n];
                (before + now[i] * 2.0 + after) / 4.0
            })
            .collect();
    }
    now
}

/// `contour` as straight sides, unchanged: what a part that cannot be softened keeps. `None` for
/// a single point.
fn polyline(contour: &[[f64; 2]], closed: bool) -> Option<Vec<PathSegment>> {
    if contour.len() < 2 {
        return None;
    }
    let at = |p: &[f64; 2]| DocumentPoint::new(p[0], p[1]).ok();
    let mut out = vec![PathSegment::MoveTo(at(&contour[0])?)];
    for p in &contour[1..] {
        out.push(PathSegment::LineTo(at(p)?));
    }
    if closed {
        out.push(PathSegment::Close);
    }
    Some(out)
}

fn point(p: DVec2) -> Option<DocumentPoint> {
    DocumentPoint::new(p.x, p.y).ok()
}

/// The commands that smooth every shape among `selected`, as one undo step; `None` when none
/// of them is a shape that can be smoothed.
pub fn smooth_selection(
    document: &Document,
    scene: SceneId,
    selected: &[SpanRef],
) -> Option<Vec<Command>> {
    each_element(document, selected, |doc, at| {
        let Content::Shape(shape) = find_element(doc, scene, at)? else {
            return None;
        };
        let smooth = smoothed(shape)?;
        replace_element(doc, scene, at, Content::Shape(smooth))
    })
}

#[cfg(test)]
mod tests;
