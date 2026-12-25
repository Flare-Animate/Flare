//! The width profile of a Paint Brush line: the brush's width factor along the line, read evenly
//! by length and simplified to the few points a profile keeps.

use flare_document::{MAX_WIDTH_POINTS, WidthPoint, WidthProfile};
use flare_input::InputSample;

/// How many evenly spaced places along the line the factors are read at before simplifying.
pub const PROFILE_SAMPLES: usize = 256;

/// How far a width point may stand from the line between its neighbours, as a factor of the
/// stroke's width, before it is kept. Widened until the profile fits [`MAX_WIDTH_POINTS`].
const PROFILE_TOLERANCE: f32 = 0.015;

/// The profile of the factors at each `spine` point (as the brush gives them, see
/// [`crate::brush::BrushStroke::width_factors`]), read along the line by length; `None` when the
/// line has one width, which is a plain stroke.
pub fn width_profile(spine: &[InputSample], factors: &[f64]) -> Option<WidthProfile> {
    let places: Vec<f64> = (0..PROFILE_SAMPLES)
        .map(|i| i as f64 / (PROFILE_SAMPLES - 1) as f64)
        .collect();
    let read = factors_along(spine, factors, &places);
    let samples: Vec<(f32, f32)> = places
        .iter()
        .zip(read)
        .map(|(t, f)| (*t as f32, f as f32))
        .collect();
    let points = simplify(&samples)
        .into_iter()
        .map(|(t, f)| WidthPoint::new(t, f, f))
        .collect();
    WidthProfile::new(points)
}

/// The factor at each of `places`, each a fraction (0 to 1) of the spine's length: the spine
/// points' factors, blended linearly between the two points either side of the place.
pub(super) fn factors_along(spine: &[InputSample], factors: &[f64], places: &[f64]) -> Vec<f64> {
    let lengths = cumulative(spine.iter().map(|s| (s.x, s.y)));
    let total = lengths.last().copied().unwrap_or(0.0);
    let last = lengths.len().saturating_sub(1);
    places
        .iter()
        .map(|u| {
            if last == 0 || factors.len() <= last {
                return factors.first().copied().unwrap_or(1.0);
            }
            let at = u.clamp(0.0, 1.0) * total;
            let j = lengths.partition_point(|d| *d <= at).clamp(1, last);
            let (a, b) = (lengths[j - 1], lengths[j]);
            let blend = if b > a {
                ((at - a) / (b - a)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            factors[j - 1] + (factors[j] - factors[j - 1]) * blend
        })
        .collect()
}

/// The length from the start to each point of `points`, as a fraction of the whole (0 at the
/// start, 1 at the end); all zero for a line that has no length.
pub(super) fn cumulative(points: impl Iterator<Item = (f64, f64)>) -> Vec<f64> {
    let mut out = Vec::new();
    let mut total = 0.0;
    let mut previous: Option<(f64, f64)> = None;
    for (x, y) in points {
        if let Some((px, py)) = previous {
            total += (x - px).hypot(y - py);
        }
        out.push(total);
        previous = Some((x, y));
    }
    if total > 0.0 {
        for d in &mut out {
            *d /= total;
        }
    }
    out
}

/// The fewest of `points` that stay within the tolerance of the line between the points kept
/// around them (Ramer–Douglas–Peucker over position and factor), widened until at most
/// [`MAX_WIDTH_POINTS`] remain. The first and last always stay.
fn simplify(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut tolerance = PROFILE_TOLERANCE;
    loop {
        let kept = simplify_within(points, tolerance);
        if kept.len() <= MAX_WIDTH_POINTS {
            return kept;
        }
        tolerance *= 1.5;
    }
}

fn simplify_within(points: &[(f32, f32)], tolerance: f32) -> Vec<(f32, f32)> {
    let n = points.len();
    if n <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0, n - 1)];
    while let Some((a, b)) = stack.pop() {
        let ((ta, fa), (tb, fb)) = (points[a], points[b]);
        let span = tb - ta;
        let mut worst = (tolerance, None);
        for (i, &(t, f)) in points.iter().enumerate().take(b).skip(a + 1) {
            let along = if span > 0.0 { (t - ta) / span } else { 0.0 };
            let gap = (f - (fa + (fb - fa) * along)).abs();
            if gap > worst.0 {
                worst = (gap, Some(i));
            }
        }
        if let Some(i) = worst.1 {
            keep[i] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}
