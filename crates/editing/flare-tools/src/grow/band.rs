//! The geometry of growing and shrinking a fill, and of turning a line into a fill.
//!
//! A fill `P` grown by `d` is `P` together with the band of width `d` round its boundary; shrunk
//! by `d`, it is `P` without that band. The band is the union of a capsule (a rectangle with a
//! round cap at each end) for every boundary edge, so the outline is exact up to the polygon's
//! round sides. Boolean operations are `i_overlay`'s, as the cutting tools use.

use std::f64::consts::TAU;

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::common::cut::Contour;

/// Sides of the polygon that stands in for a round cap or join.
pub(crate) const ROUND_SIDES: usize = 16;

/// The most polygons one band may be made of; past it the fill is too intricate to work on.
pub(crate) const MAX_POLYGONS: usize = 60_000;

/// `contours` as the area they fill under `rule`, cleaned into loops that do not overlap: outer
/// loops and holes, in the orientation the boolean operations expect.
pub(crate) fn area(contours: &[Contour], rule: FillRule) -> Vec<Contour> {
    let none: Vec<Contour> = Vec::new();
    contours
        .overlay(&none, OverlayRule::Union, rule)
        .into_iter()
        .flatten()
        .collect()
}

/// The capsule of radius `r` along the segment `a`–`b`: a rectangle along it and a round cap at
/// each end.
fn capsule(a: [f64; 2], b: [f64; 2], r: f64, out: &mut Vec<Contour>) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    if len > 1e-9 {
        let (nx, ny) = (-dy / len * r, dx / len * r);
        // Counter-clockwise, as the discs are, so the pieces wind alike and a union keeps them all.
        out.push(vec![
            [a[0] - nx, a[1] - ny],
            [b[0] - nx, b[1] - ny],
            [b[0] + nx, b[1] + ny],
            [a[0] + nx, a[1] + ny],
        ]);
    }
    out.push(disc(a, r));
    out.push(disc(b, r));
}

/// A regular polygon of `ROUND_SIDES` sides about `c`, radius `r`.
fn disc(c: [f64; 2], r: f64) -> Contour {
    (0..ROUND_SIDES)
        .map(|i| {
            let t = TAU * i as f64 / ROUND_SIDES as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin()]
        })
        .collect()
}

/// The band of width `r` either side of the boundary of the loops `edges` (each a closed loop,
/// or an open polyline when `closed` is false for it), as the union of their capsules. `None`
/// when it would be made of too many pieces to work out at once.
pub(crate) fn boundary_band(loops: &[(Contour, bool)], r: f64) -> Option<Vec<Contour>> {
    let mut pieces: Vec<Contour> = Vec::new();
    for (points, closed) in loops {
        let n = points.len();
        if n == 0 {
            continue;
        }
        let segments = if *closed { n } else { n.saturating_sub(1) };
        for i in 0..segments {
            capsule(points[i], points[(i + 1) % n], r, &mut pieces);
            if pieces.len() > MAX_POLYGONS {
                return None;
            }
        }
        if !*closed && n == 1 {
            pieces.push(disc(points[0], r));
        }
    }
    if pieces.is_empty() {
        return Some(Vec::new());
    }
    let none: Vec<Contour> = Vec::new();
    Some(
        pieces
            .overlay(&none, OverlayRule::Union, FillRule::NonZero)
            .into_iter()
            .flatten()
            .collect(),
    )
}

/// `a` without what `b` covers, both as areas under the non-zero rule.
pub(crate) fn difference(a: &[Contour], b: &[Contour]) -> Vec<Contour> {
    a.to_vec()
        .overlay(&b.to_vec(), OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect()
}

/// The loops of `area` as closed loops, for [`boundary_band`].
pub(crate) fn closed(area: &[Contour]) -> Vec<(Contour, bool)> {
    area.iter().map(|c| (c.clone(), true)).collect()
}

/// `area` grown by `d` (`d > 0`) or shrunk by `-d` (`d < 0`): `None` when the band is too
/// intricate, and the area unchanged when `d` is zero.
pub(crate) fn offset(area: &[Contour], d: f64) -> Option<Vec<Contour>> {
    if d == 0.0 || area.is_empty() {
        return Some(area.to_vec());
    }
    let band = boundary_band(&closed(area), d.abs())?;
    if band.is_empty() {
        return Some(area.to_vec());
    }
    let op = if d > 0.0 {
        OverlayRule::Union
    } else {
        OverlayRule::Difference
    };
    Some(
        area.to_vec()
            .overlay(&band, op, FillRule::NonZero)
            .into_iter()
            .flatten()
            .collect(),
    )
}

/// The outline of a line of width `width` along `loops`: the union of the capsules of its pieces,
/// so the joins are round and so are the ends of an open line.
pub(crate) fn line_outline(loops: &[(Contour, bool)], width: f64) -> Option<Vec<Contour>> {
    boundary_band(loops, width / 2.0)
}
