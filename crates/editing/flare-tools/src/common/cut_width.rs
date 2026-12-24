//! The width profile of a piece a cut leaves from a varying stroke. A profile is kept along each
//! subpath by arc length, so a piece that covers the part of the subpath from `a` to `b` (as
//! fractions of its length) takes the profile's points in that part, stretched to the piece's own
//! length, and reversed when the piece runs back along the subpath.

use flare_document::{WidthPoint, WidthProfile};

/// The cumulative arc length of a polyline, one entry per vertex (the first is 0). `None` for a
/// line of no length.
fn cumulative(line: &[[f64; 2]]) -> Option<Vec<f64>> {
    let mut acc = Vec::with_capacity(line.len());
    let mut total = 0.0;
    for (i, p) in line.iter().enumerate() {
        if i > 0 {
            let q = line.get(i - 1)?;
            total += ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        }
        acc.push(total);
    }
    (total > 1e-9 && total.is_finite()).then_some(acc)
}

/// The arc length along `line` of the point of it nearest `p`, and the distance from `p` to it.
fn project(line: &[[f64; 2]], cum: &[f64], p: [f64; 2]) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for (i, w) in line.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (qx, qy) = (a[0] + dx * t, a[1] + dy * t);
        let dist = ((p[0] - qx).powi(2) + (p[1] - qy).powi(2)).sqrt();
        let seg = len2.sqrt();
        let s = cum.get(i)? + seg * t;
        if best.is_none_or(|(_, d)| dist < d) {
            best = Some((s, dist));
        }
    }
    best
}

/// The index of the subpath of `lines` nearest `p`.
pub(super) fn owner(lines: &[Vec<[f64; 2]>], p: [f64; 2]) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let cum = cumulative(line)?;
            project(line, &cum, p).map(|(_, d)| (i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The profile of `piece`, a part of `line` (one subpath of the original shape), from `profile`.
pub(super) fn piece_profile(
    profile: &WidthProfile,
    line: &[[f64; 2]],
    piece: &[[f64; 2]],
) -> Option<WidthProfile> {
    let cum = cumulative(line)?;
    let total = *cum.last()?;
    let (&first, &last) = (piece.first()?, piece.last()?);
    let (s0, _) = project(line, &cum, first)?;
    let (s1, _) = project(line, &cum, last)?;
    let reversed = s1 < s0;
    let (lo, hi) = (s0.min(s1) / total, s0.max(s1) / total);
    if hi - lo <= 1e-9 {
        return None;
    }
    let stretch = |t: f64| ((t - lo) / (hi - lo)).clamp(0.0, 1.0);
    let mut points: Vec<WidthPoint> = Vec::new();
    let mut push = |t: f64, (left, right): (f32, f32)| {
        let t = if reversed {
            1.0 - stretch(t)
        } else {
            stretch(t)
        };
        let (left, right) = if reversed {
            (right, left)
        } else {
            (left, right)
        };
        points.push(WidthPoint::new(t as f32, left, right));
    };
    push(lo, profile.at(lo as f32));
    for p in profile.points() {
        let t = f64::from(p.t);
        if t > lo && t < hi {
            push(t, (p.left, p.right));
        }
    }
    push(hi, profile.at(hi as f32));
    WidthProfile::new(points)
}
