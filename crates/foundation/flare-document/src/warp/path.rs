//! A shape's outline as polylines, for warping: each curve is sampled finely enough that a bend
//! between two samples is too small to see, and the total is bounded by [`MAX_WARP_POINTS`].

use flare_core::DocumentPoint;
use glamx::DVec2;

use super::{MAX_WARP_POINTS, WarpError};
use crate::shape::PathSegment;

/// The longest a sample of a curve may run, in document units.
const SAMPLE_LENGTH: f64 = 1.0;
/// The most samples one curve takes, however long it is.
const MAX_SAMPLES_PER_CURVE: usize = 256;

/// One subpath of an outline, as points. A closed one returns to its first point.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub points: Vec<DVec2>,
    pub closed: bool,
}

/// The subpaths of `path` as polylines, refused when they would take more than
/// [`MAX_WARP_POINTS`] points.
pub fn flatten(path: &[PathSegment]) -> Result<Vec<Polyline>, WarpError> {
    let mut lines: Vec<Polyline> = Vec::new();
    let mut current: Option<DVec2> = None;
    let mut total = 0usize;
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) => {
                let p = p.as_vec();
                lines.push(Polyline {
                    points: vec![p],
                    closed: false,
                });
                current = Some(p);
                total += 1;
            }
            PathSegment::LineTo(p) => {
                let p = p.as_vec();
                if let Some(line) = lines.last_mut() {
                    line.points.push(p);
                }
                current = Some(p);
                total += 1;
            }
            PathSegment::CubicTo(a, b, c) => {
                let Some(start) = current else { continue };
                let (a, b, c) = (a.as_vec(), b.as_vec(), c.as_vec());
                let steps = samples(start, a, b, c);
                if let Some(line) = lines.last_mut() {
                    for k in 1..=steps {
                        line.points
                            .push(cubic(start, a, b, c, k as f64 / steps as f64));
                    }
                }
                current = Some(c);
                total += steps;
            }
            PathSegment::Close => {
                if let Some(line) = lines.last_mut() {
                    line.closed = true;
                }
                current = None;
            }
        }
        if total > MAX_WARP_POINTS {
            return Err(WarpError::TooManyPoints(total));
        }
    }
    Ok(lines)
}

/// How many straight pieces a curve is drawn as: its control polygon's length in samples.
fn samples(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2) -> usize {
    let length = (p1 - p0).length() + (p2 - p1).length() + (p3 - p2).length();
    ((length / SAMPLE_LENGTH).ceil() as usize).clamp(1, MAX_SAMPLES_PER_CURVE)
}

fn cubic(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2, t: f64) -> DVec2 {
    let u = 1.0 - t;
    p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
}

/// The outline `path` bent through `warp`, as segments: each subpath a polyline. `None` when the
/// warp has no pins, or the outline is too long to bend (it is then drawn as it was, and an export
/// says so).
pub fn warp_path(warp: &super::Warp, path: &[PathSegment]) -> Option<Vec<PathSegment>> {
    if warp.is_empty() {
        return None;
    }
    let lines = flatten(path).ok()?;
    let mut out = Vec::new();
    for line in lines {
        let moved = super::warp_points(warp.pins(), &line.points);
        for (i, p) in moved.into_iter().enumerate() {
            let at = DocumentPoint::new(p.x, p.y).ok()?;
            out.push(if i == 0 {
                PathSegment::MoveTo(at)
            } else {
                PathSegment::LineTo(at)
            });
        }
        if line.closed {
            out.push(PathSegment::Close);
        }
    }
    Some(out)
}
