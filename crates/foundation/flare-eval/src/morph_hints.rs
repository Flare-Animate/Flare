//! Shape hints in the morph: a hint pins a point on the start shape's outline to the point on the
//! end shape's outline it becomes, so the in-between keeps those two points in step.
//!
//! The method, from the public literature on polygon and Bézier blending (not copied from any
//! program): each outline is cut at its hinted points, so the pieces between consecutive hints
//! correspond in order; the outlines that hints join pair with each other, the rest pair by size;
//! and inside each pair of pieces, points correspond by how far along the piece they are, so a
//! hint next to an anchor does not leave a sliver to fold through. Hints that cross the order of
//! the others are dropped, and a hint that is not placed on an outline changes nothing.

use flare_document::{MAX_SHAPE_HINTS, Shape, ShapeHint};
use glamx::DVec2;

use crate::morph::{Contour, area, collapsed, contours, reversed};

mod pair;
use pair::hinted_pair;

/// How far (in layer units) a hint may sit from an outline and still count as placed on it.
pub const HINT_TOLERANCE: f64 = 0.5;

/// Coarse samples per cubic before the nearest-point search refines.
const NEAREST_SAMPLES: usize = 16;
/// Parameters this close count as the same place (or as an anchor).
const PARAM_EPS: f64 = 1e-4;

/// A place on a contour: piece `piece` at parameter `t` (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct At {
    piece: usize,
    t: f64,
}

impl At {
    fn param(self) -> f64 {
        self.piece as f64 + self.t
    }
}

/// The point where piece `i` starts: the contour's start for the first, the last end before it.
fn piece_start(c: &Contour, i: usize) -> DVec2 {
    if i == 0 {
        c.start
    } else {
        c.pieces.get(i - 1).map_or(c.start, |p| p[2])
    }
}

fn cubic_at(a: DVec2, g: &[DVec2; 3], t: f64) -> DVec2 {
    let u = 1.0 - t;
    a * (u * u * u) + g[0] * (3.0 * u * u * t) + g[1] * (3.0 * u * t * t) + g[2] * (t * t * t)
}

/// The place on `c` nearest `p`, the point there and its squared distance to `p`.
pub(crate) fn nearest_on(c: &Contour, p: DVec2) -> Option<(At, DVec2, f64)> {
    let d2 = |q: DVec2| (q - p).length_squared();
    // Every piece's end is on the outline, so the nearest end bounds the answer from above: a
    // piece whose box is farther than that cannot hold the nearest point, and need not be sampled.
    let bound = (0..c.pieces.len())
        .filter_map(|i| c.pieces.get(i).map(|g| d2(piece_start(c, i)).min(d2(g[2]))))
        .fold(f64::INFINITY, f64::min);
    let mut best: Option<(At, DVec2, f64)> = None;
    for (i, g) in c.pieces.iter().enumerate() {
        let a = piece_start(c, i);
        // A cubic lies inside its control points' box: skip pieces that cannot be nearer.
        let limit = best.map_or(bound, |(_, _, bd)| bd.min(bound));
        if limit.is_finite() {
            let xs = [a.x, g[0].x, g[1].x, g[2].x];
            let ys = [a.y, g[0].y, g[1].y, g[2].y];
            let lo = DVec2::new(
                xs.iter().copied().fold(f64::MAX, f64::min),
                ys.iter().copied().fold(f64::MAX, f64::min),
            );
            let hi = DVec2::new(
                xs.iter().copied().fold(f64::MIN, f64::max),
                ys.iter().copied().fold(f64::MIN, f64::max),
            );
            let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
            let dy = (lo.y - p.y).max(p.y - hi.y).max(0.0);
            if dx * dx + dy * dy > limit {
                continue;
            }
        }
        let (mut bt, mut bdist) = (0.0f64, f64::INFINITY);
        for k in 0..=NEAREST_SAMPLES {
            let t = k as f64 / NEAREST_SAMPLES as f64;
            let d = d2(cubic_at(a, g, t));
            if d < bdist {
                (bt, bdist) = (t, d);
            }
        }
        // A ternary search round the best sample (the distance is unimodal that close), then
        // Newton steps on its derivative, (B - p)·B', which crosses zero sharply where the squared
        // distance is flat.
        let h = 1.0 / NEAREST_SAMPLES as f64;
        let (blo, bhi) = ((bt - h).max(0.0), (bt + h).min(1.0));
        let (mut lo, mut hi) = (blo, bhi);
        for _ in 0..10 {
            let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if d2(cubic_at(a, g, m1)) < d2(cubic_at(a, g, m2)) {
                hi = m2;
            } else {
                lo = m1;
            }
        }
        let mut t = (lo + hi) * 0.5;
        for _ in 0..4 {
            let [b, c2, d] = *g;
            let u = 1.0 - t;
            let d1 = (b - a) * (3.0 * u * u) + (c2 - b) * (6.0 * u * t) + (d - c2) * (3.0 * t * t);
            let d2v = (c2 - b * 2.0 + a) * (6.0 * u) + (d - c2 * 2.0 + b) * (6.0 * t);
            let e = cubic_at(a, g, t) - p;
            let (f1, f2) = (e.dot(d1), d1.dot(d1) + e.dot(d2v));
            if f2.abs() < 1e-12 || !f2.is_finite() {
                break;
            }
            t = (t - f1 / f2).clamp(blo, bhi);
        }
        let q = cubic_at(a, g, t);
        let (t, q, d) = if d2(q) <= bdist {
            (t, q, d2(q))
        } else {
            (bt, cubic_at(a, g, bt), bdist)
        };
        if best.is_none_or(|(_, _, b)| d < b) {
            best = Some((At { piece: i, t }, q, d));
        }
    }
    best.filter(|(_, q, d)| q.is_finite() && d.is_finite())
}

/// The contour of `cs` nearest `p`, the place on it, the point there and its squared distance.
fn locate(cs: &[Contour], p: DVec2) -> Option<(usize, At, DVec2, f64)> {
    let mut best: Option<(usize, At, DVec2, f64)> = None;
    for (i, c) in cs.iter().enumerate() {
        if let Some((at, q, d)) = nearest_on(c, p)
            && best.is_none_or(|b| d < b.3)
        {
            best = Some((i, at, q, d));
        }
    }
    best
}

/// The point on `shape`'s outline nearest `p`, and its distance from `p`. `None` for a shape with
/// no outline.
pub fn nearest_outline_point(shape: &Shape, p: DVec2) -> Option<(DVec2, f64)> {
    let cs = contours(shape.path())?;
    locate(&cs, p).map(|(_, _, q, d2)| (q, d2.sqrt()))
}

/// The hints a morph of `a` to `b` steers by: those placed on both outlines, as the points on
/// those outlines (each in its own shape's coordinates). An unplaced or half-placed hint is left
/// out, and only the first [`MAX_SHAPE_HINTS`] are read.
pub(crate) fn usable(a: &Shape, b: &Shape, hints: &[ShapeHint]) -> Vec<(DVec2, DVec2)> {
    let placed = |shape: &Shape, p: DVec2| {
        nearest_outline_point(shape, p).filter(|&(_, d)| d <= HINT_TOLERANCE)
    };
    hints
        .iter()
        .take(MAX_SHAPE_HINTS)
        .filter_map(|h| {
            let (on_a, _) = placed(a, h.start().as_vec())?;
            let (on_b, _) = placed(b, h.end().as_vec())?;
            Some((on_a, on_b))
        })
        .collect()
}

/// The pairs of contours a morph blends, with the flag that says the hints already aligned the
/// pair (so it is not turned again). Without usable hints this is the usual pairing by index.
pub(crate) fn index_pairs(
    from: Vec<Contour>,
    to: Vec<Contour>,
) -> Option<Vec<(Contour, Contour, bool)>> {
    let count = from.len().max(to.len());
    let mut pairs = Vec::with_capacity(count);
    for index in 0..count {
        let (left, right) = match (from.get(index), to.get(index)) {
            (Some(l), Some(r)) => (l.clone(), r.clone()),
            (Some(l), None) => (l.clone(), collapsed(l)),
            (None, Some(r)) => (collapsed(r), r.clone()),
            (None, None) => return None,
        };
        pairs.push((left, right, false));
    }
    Some(pairs)
}

/// The pairs of contours steered by hints (each `(p, q)` a place on `from`'s outline and the place
/// on `to`'s it becomes). Contours a hint joins pair with each other (the first hint on a contour
/// decides); the rest pair by size, largest first.
pub(crate) fn hinted_pairs(
    from: &[Contour],
    to: &[Contour],
    hints: &[(DVec2, DVec2)],
) -> Option<Vec<(Contour, Contour, bool)>> {
    let joins: Vec<(usize, usize, DVec2, DVec2)> = hints
        .iter()
        .filter_map(|&(p, q)| {
            let (i, _, pp, _) = locate(from, p)?;
            let (j, _, qq, _) = locate(to, q)?;
            Some((i, j, pp, qq))
        })
        .collect();
    let mut forced: Vec<(usize, usize)> = Vec::new();
    for &(i, j, _, _) in &joins {
        if !forced.iter().any(|&(x, y)| x == i || y == j) {
            forced.push((i, j));
        }
    }
    let order = |v: &[Contour], taken: &dyn Fn(usize) -> bool| -> Vec<usize> {
        let mut idx: Vec<usize> = (0..v.len()).filter(|&i| !taken(i)).collect();
        idx.sort_by(|&i, &j| {
            let (ai, aj) = (
                v.get(i).map_or(0.0, |c| area(c).abs()),
                v.get(j).map_or(0.0, |c| area(c).abs()),
            );
            aj.total_cmp(&ai)
        });
        idx
    };
    let oa = order(from, &|i| forced.iter().any(|f| f.0 == i));
    let ob = order(to, &|j| forced.iter().any(|f| f.1 == j));
    let n = oa.len().max(ob.len());
    let rows: Vec<(Option<usize>, Option<usize>)> = forced
        .iter()
        .map(|&(i, j)| (Some(i), Some(j)))
        .chain((0..n).map(|r| (oa.get(r).copied(), ob.get(r).copied())))
        .collect();
    let mut out = Vec::with_capacity(rows.len());
    for (ia, ib) in rows {
        let x = ia.and_then(|i| from.get(i)).cloned();
        let y = ib.and_then(|j| to.get(j)).cloned();
        let (mut x, mut y) = match (x, y) {
            (Some(x), Some(y)) => (x, y),
            // Grow from (or shrink to) a point at the middle of the partner.
            (Some(x), None) => {
                let p = collapsed(&x);
                (x, p)
            }
            (None, Some(y)) => (collapsed(&y), y),
            (None, None) => continue,
        };
        // An open and a closed contour blend as two open ones.
        if x.closed != y.closed {
            x.closed = false;
            y.closed = false;
        }
        if x.closed && area(&x) * area(&y) < 0.0 {
            y = reversed(&y);
        }
        let here: Vec<(DVec2, DVec2)> = joins
            .iter()
            .filter(|h| Some(h.0) == ia && Some(h.1) == ib)
            .map(|h| (h.2, h.3))
            .collect();
        match (!here.is_empty())
            .then(|| hinted_pair(&x, &y, &here))
            .flatten()
        {
            Some((hx, hy)) => out.push((hx, hy, true)),
            None => out.push((x, y, false)),
        }
    }
    Some(out)
}
