//! A variable-width stroke as filled outline. Each straight piece of a subpath becomes a
//! trapezoid with its ends' widths on each side, and each sample point gets a half-disc per side
//! with that side's width, so bends and ends are round. Every piece is wound the same way, so the
//! union that the non-zero fill draws is the stroke, with no offset curve to self-intersect.

use std::f64::consts::PI;

use flare_core::DocumentPoint;
use glamx::DVec2;

use super::measure::{Sub, left_normal, subpaths};
use super::profile::WidthProfile;
use crate::shape::PathSegment;

/// The most samples a subpath takes, however long it is.
const MAX_SAMPLES_PER_SUB: usize = 2048;
/// The most samples all the subpaths of a shape take together: a larger outline is not made.
const MAX_SAMPLES: usize = 8192;
/// Straight steps in a half-disc's arc.
const HALF_TURNS: usize = 8;

/// The outline of `path` stroked with a variable width. `half` is the nominal half-width in the
/// path's own units; `round_ends` closes open ends with a half-disc on each side (a butt end is
/// left square). `None` when the outline would be too large to make: the stroke is then drawn at
/// its nominal width.
pub fn variable_outline(
    path: &[PathSegment],
    half: f64,
    profile: &WidthProfile,
    round_ends: bool,
) -> Option<Vec<PathSegment>> {
    if !(half.is_finite() && half > 0.0) {
        return None;
    }
    let mut pieces: Vec<Vec<DVec2>> = Vec::new();
    let mut budget = 0usize;
    for sub in subpaths(path)? {
        let n = ((sub.length / 2.0).ceil() as usize).clamp(2, MAX_SAMPLES_PER_SUB);
        budget += n + 1;
        if budget > MAX_SAMPLES {
            return None;
        }
        stroke_subpath(&sub, n, profile, half, round_ends, &mut pieces);
    }
    to_segments(&pieces)
}

/// One sampled point of a subpath, with its direction and its two half-widths.
struct Sample {
    p: DVec2,
    dir: DVec2,
    left: f64,
    right: f64,
}

fn stroke_subpath(
    sub: &Sub,
    n: usize,
    profile: &WidthProfile,
    half: f64,
    round_ends: bool,
    pieces: &mut Vec<Vec<DVec2>>,
) {
    // Samples evenly by arc length: `n` pieces, and `n + 1` points unless the subpath is closed.
    let count = if sub.closed { n } else { n + 1 };
    let points: Vec<DVec2> = (0..count)
        .map(|k| sub.at(sub.length * k as f64 / n as f64).0)
        .collect();
    let m = points.len();
    let next = |k: usize| if sub.closed { (k + 1) % m } else { k + 1 };
    // Each piece's unit direction (zero where two points coincide).
    let count_pieces = if sub.closed { m } else { m - 1 };
    let piece_dir: Vec<DVec2> = (0..count_pieces)
        .map(|j| (points[next(j) % m] - points[j]).normalize_or_zero())
        .collect();
    let samples: Vec<Sample> = (0..m)
        .map(|k| {
            let before = if k == 0 && !sub.closed {
                None
            } else {
                piece_dir.get(if k == 0 { m - 1 } else { k - 1 }).copied()
            };
            let after = piece_dir.get(k).copied();
            let dir = match (before, after) {
                (Some(a), Some(b)) => match (a + b).normalize_or_zero() {
                    bisector if bisector == DVec2::ZERO => b,
                    bisector => bisector,
                },
                (None, Some(b)) | (Some(b), None) => b,
                (None, None) => DVec2::ZERO,
            };
            let t = (k as f64 / n as f64) as f32;
            let (l, r) = profile.at(t);
            Sample {
                p: points[k],
                dir,
                left: f64::from(l) * half,
                right: f64::from(r) * half,
            }
        })
        .collect();
    // The trapezoids, one per piece, with the piece's own normal.
    for (j, &d) in piece_dir.iter().enumerate() {
        if d == DVec2::ZERO {
            continue;
        }
        let (a, b) = (&samples[j], &samples[next(j) % m]);
        let nrm = left_normal(d);
        pieces.push(vec![
            a.p + nrm * a.left,
            b.p + nrm * b.left,
            b.p - nrm * b.right,
            a.p - nrm * a.right,
        ]);
    }
    // The half-discs at the points: round joins, and round ends unless the end is butt.
    for (k, s) in samples.iter().enumerate() {
        let end = !sub.closed && (k == 0 || k + 1 == m);
        if end && !round_ends || s.dir == DVec2::ZERO {
            continue;
        }
        let nrm = left_normal(s.dir);
        if s.left > 0.0 {
            pieces.push(half_disc(s.p, s.dir, nrm, s.left));
        }
        if s.right > 0.0 {
            pieces.push(half_disc(s.p, s.dir, -nrm, s.right));
        }
    }
}

/// The half-disc of radius `r` about `c` on the side `side` points to, its diameter along `dir`.
fn half_disc(c: DVec2, dir: DVec2, side: DVec2, r: f64) -> Vec<DVec2> {
    let mut poly = Vec::with_capacity(HALF_TURNS + 2);
    poly.push(c);
    for i in 0..=HALF_TURNS {
        let phi = PI * i as f64 / HALF_TURNS as f64;
        poly.push(c + (dir * phi.cos() + side * phi.sin()) * r);
    }
    poly
}

/// The outline as subpaths: each polygon wound counter-clockwise (positive area), so that the
/// non-zero fill of all of them is their union. Degenerate ones are dropped.
fn to_segments(pieces: &[Vec<DVec2>]) -> Option<Vec<PathSegment>> {
    let mut out = Vec::new();
    for poly in pieces {
        let area: f64 = poly
            .iter()
            .zip(poly.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        if area.abs() < 1e-12 {
            continue;
        }
        let mut ordered: Vec<DVec2> = poly.clone();
        if area < 0.0 {
            ordered.reverse();
        }
        for (i, p) in ordered.iter().enumerate() {
            let at = DocumentPoint::new(p.x, p.y).ok()?;
            out.push(if i == 0 {
                PathSegment::MoveTo(at)
            } else {
                PathSegment::LineTo(at)
            });
        }
        out.push(PathSegment::Close);
    }
    (!out.is_empty()).then_some(out)
}
