//! Modify > Shape > Smooth, as in Animate: the selected lines and fills lose their small bumps
//! and corners and come out as a few soft curves. Each Smooth softens a little more.

use emath::Pos2;
use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Document, PathSegment, Shape};

use crate::common::cut::subpaths;
use crate::common::{SpanRef, each_element, find_element, replace_element};
use crate::pencil::smooth_path;

/// How far, as a share of the shape's size, the smoothed outline may stray from the old one.
const STRAY: f32 = 0.002;

/// How far apart, as a share of the shape's size, points are set along straight sides before
/// smoothing, so only corners round off and long sides stay where they are.
const SPACING: f32 = 0.04;

/// `shape` smoothed: each part of its outline averaged with its neighbours and redrawn as soft
/// curves through fewer points. `None` for text (break it apart first, as in Animate) or an
/// outline that would not be a valid path.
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
    let tolerance = (size as f32 * STRAY).max(0.25);
    let mut path = Vec::new();
    for (contour, closed) in parts {
        let mut points: Vec<Pos2> = contour
            .iter()
            .map(|p| Pos2::new(p[0] as f32, p[1] as f32))
            .collect();
        if closed && points.first() == points.last() {
            points.pop();
        }
        let points = averaged(&densified(&points, closed, size as f32 * SPACING), closed);
        // Straight runs keep their points, so a curve through them stays on the line; only
        // points that add nothing on a curve already this smooth are dropped.
        let kept = thinned(&points, closed, tolerance);
        let soft = if closed {
            closed_curve(&kept)
        } else {
            smooth_path(&kept)
        };
        // A part too small to soften (a dot, a sliver of two points) stays as it was, so the
        // rest of the shape is still smoothed.
        match soft.or_else(|| polyline(&contour, closed)) {
            Some(segments) => path.extend(segments),
            None => continue,
        }
    }
    Shape::new(shape.id(), path, shape.fill())
        .ok()
        .map(|s| s.painted_like(shape))
}

/// A closed loop of soft curves through `points`, round at its seam too.
fn closed_curve(points: &[Pos2]) -> Option<Vec<PathSegment>> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let at = |i: usize| points[i % n];
    let mut out = vec![PathSegment::MoveTo(point(points[0])?)];
    for i in 0..n {
        let (p0, p1, p2, p3) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
        let c1 = p1 + (p2 - p0) / 6.0;
        let c2 = p2 - (p3 - p1) / 6.0;
        out.push(PathSegment::CubicTo(point(c1)?, point(c2)?, point(p2)?));
    }
    out.push(PathSegment::Close);
    Some(out)
}

/// `contour` as straight sides, unchanged: what a part that cannot be softened keeps. `None` for
/// a single point.
fn polyline(contour: &[[f64; 2]], closed: bool) -> Option<Vec<PathSegment>> {
    if contour.len() < 2 {
        return None;
    }
    let at = |p: &[f64; 2]| flare_core::DocumentPoint::new(p[0], p[1]).ok();
    let mut out = vec![PathSegment::MoveTo(at(&contour[0])?)];
    for p in &contour[1..] {
        out.push(PathSegment::LineTo(at(p)?));
    }
    if closed {
        out.push(PathSegment::Close);
    }
    Some(out)
}

fn point(p: Pos2) -> Option<flare_core::DocumentPoint> {
    flare_core::DocumentPoint::new(f64::from(p.x), f64::from(p.y)).ok()
}

/// `points` without those that sit within `tolerance` of the straight line between their two
/// neighbours, unless that would leave a long gap: one point in three is always kept, so long
/// straight sides keep points to hold the curve to them.
fn thinned(points: &[Pos2], closed: bool, tolerance: f32) -> Vec<Pos2> {
    let n = points.len();
    if n < 4 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    let mut skipped = 0;
    for i in 0..n {
        let ends = !closed && (i == 0 || i == n - 1);
        let (before, after) = (points[(i + n - 1) % n], points[(i + 1) % n]);
        let chord = after - before;
        let off = if chord.length() > 1e-6 {
            (points[i] - before)
                .dot(egui_perp(chord.normalized()))
                .abs()
        } else {
            0.0
        };
        if ends || off > tolerance || skipped >= 2 {
            out.push(points[i]);
            skipped = 0;
        } else {
            skipped += 1;
        }
    }
    if out.len() < 3 { points.to_vec() } else { out }
}

fn egui_perp(v: emath::Vec2) -> emath::Vec2 {
    emath::Vec2::new(-v.y, v.x)
}

/// `points` with more put along every side longer than `step`.
fn densified(points: &[Pos2], closed: bool, step: f32) -> Vec<Pos2> {
    let step = step.max(0.5);
    let n = points.len();
    let sides = if closed { n } else { n.saturating_sub(1) };
    let mut out = Vec::with_capacity(n);
    for i in 0..sides {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let pieces = ((a.distance(b) / step).ceil() as usize).clamp(1, 64);
        for k in 0..pieces {
            out.push(a.lerp(b, k as f32 / pieces as f32));
        }
    }
    if !closed && let Some(last) = points.last() {
        out.push(*last);
    }
    out
}

/// Each point moved halfway toward the middle of its neighbours; an open line keeps its ends.
fn averaged(points: &[Pos2], closed: bool) -> Vec<Pos2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    (0..n)
        .map(|i| {
            let ends = !closed && (i == 0 || i == n - 1);
            if ends {
                return points[i];
            }
            let before = points[(i + n - 1) % n];
            let after = points[(i + 1) % n];
            let middle = Pos2::new((before.x + after.x) / 2.0, (before.y + after.y) / 2.0);
            points[i].lerp(middle, 0.5)
        })
        .collect()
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
