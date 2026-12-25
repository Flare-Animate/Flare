//! Fritsch–Carlson monotone cubic interpolation of one width channel.

use super::profile::WidthPoint;

/// The value of channel `v` at `t` on the monotone cubic through `points` (sorted by `t`). Before
/// the first point and after the last the value holds.
pub(super) fn monotone(points: &[WidthPoint], t: f32, v: impl Fn(&WidthPoint) -> f32) -> f32 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return 1.0;
    };
    if t <= first.t {
        return v(first);
    }
    if t >= last.t {
        return v(last);
    }
    let k = points.partition_point(|p| p.t <= t).saturating_sub(1);
    let (Some(p0), Some(p1)) = (points.get(k), points.get(k + 1)) else {
        return v(last);
    };
    let h = p1.t - p0.t;
    if h <= 0.0 {
        return v(p1);
    }
    let (m0, m1) = (tangent(points, k, &v), tangent(points, k + 1, &v));
    let s = (t - p0.t) / h;
    let (s2, s3) = (s * s, s * s * s);
    let out = (2.0 * s3 - 3.0 * s2 + 1.0) * v(p0)
        + (s3 - 2.0 * s2 + s) * h * m0
        + (-2.0 * s3 + 3.0 * s2) * v(p1)
        + (s3 - s2) * h * m1;
    // Rounding only: the curve stays between its two points.
    out.clamp(v(p0).min(v(p1)), v(p0).max(v(p1)))
}

/// The slope of the segment from point `i` to `i + 1`, when there is one.
fn slope(points: &[WidthPoint], i: usize, v: &impl Fn(&WidthPoint) -> f32) -> Option<f32> {
    let (a, b) = (points.get(i)?, points.get(i + 1)?);
    let d = b.t - a.t;
    (d > 0.0).then(|| (v(b) - v(a)) / d)
}

/// The tangent at point `i`: zero at a local extremum (where the neighbouring slopes differ in
/// sign), else the harmonic mean of the two slopes, which keeps the curve monotone between points.
fn tangent(points: &[WidthPoint], i: usize, v: &impl Fn(&WidthPoint) -> f32) -> f32 {
    let before = i.checked_sub(1).and_then(|j| slope(points, j, v));
    let after = slope(points, i, v);
    match (before, after) {
        (Some(a), Some(b)) if a * b > 0.0 => 2.0 * a * b / (a + b),
        (Some(_), Some(_)) => 0.0,
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 0.0,
    }
}
