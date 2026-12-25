//! Where a point is on a stroke: the Width tool finds the nearest place to the pointer, and
//! reads the widths there.

use glamx::DVec2;

use super::measure::{left_normal, subpaths};
use crate::shape::PathSegment;

/// A place on a stroke nearest a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokePlace {
    /// The subpath it is on.
    pub sub: usize,
    /// Its position along the subpath, `0..=1` by arc length.
    pub t: f32,
    /// How far the point is from the stroke's centre line, in the path's units.
    pub distance: f64,
    /// `1` on the left of the direction of travel, `-1` on the right.
    pub side: i8,
}

/// The place on `path` nearest `p` (in the path's own units); `None` for an empty path.
pub fn place_on_stroke(path: &[PathSegment], p: DVec2) -> Option<StrokePlace> {
    let mut best: Option<StrokePlace> = None;
    for (i, sub) in subpaths(path)?.iter().enumerate() {
        for j in 0..sub.segments() {
            let (a, b, s0, s1) = sub.segment(j);
            let ab = b - a;
            let len2 = ab.dot(ab);
            let u = if len2 > 0.0 {
                ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = a + ab * u;
            let distance = (p - q).length();
            if best.is_none_or(|b| distance < b.distance) {
                let side = if (p - q).dot(left_normal(ab.normalize_or_zero())) >= 0.0 {
                    1
                } else {
                    -1
                };
                let s = s0 + (s1 - s0) * u;
                let t = if sub.length > 0.0 {
                    (s / sub.length) as f32
                } else {
                    0.0
                };
                best = Some(StrokePlace {
                    sub: i,
                    t,
                    distance,
                    side,
                });
            }
        }
    }
    best
}

/// The centre of `path`'s subpath `sub` at `t`, and the unit normal on its left there.
pub fn section_at(path: &[PathSegment], sub: usize, t: f32) -> Option<(DVec2, DVec2)> {
    let subs = subpaths(path)?;
    let s = subs.get(sub)?;
    let (pos, dir) = s.at(s.length * f64::from(t.clamp(0.0, 1.0)));
    Some((pos, left_normal(dir)))
}

/// [`section_at`] for several places at once: each `(subpath, t)` query, in order, with the path
/// flattened once. `None` for a query that names no place on the path.
pub fn sections_at(path: &[PathSegment], queries: &[(usize, f32)]) -> Vec<Option<(DVec2, DVec2)>> {
    let Some(subs) = subpaths(path) else {
        return vec![None; queries.len()];
    };
    queries
        .iter()
        .map(|&(sub, t)| {
            let s = subs.get(sub)?;
            let (pos, dir) = s.at(s.length * f64::from(t.clamp(0.0, 1.0)));
            Some((pos, left_normal(dir)))
        })
        .collect()
}
