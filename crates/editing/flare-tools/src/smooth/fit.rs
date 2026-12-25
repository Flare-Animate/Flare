//! Few cubic curves for many points: the fit Smooth draws a hand-drawn outline with. A shaky
//! circle of hundreds of points comes out as a handful of curves. After Philip J. Schneider,
//! "An Algorithm for Automatically Fitting Digitized Curves" (Graphics Gems, 1990).

use glamx::DVec2;

/// One cubic of a fitted outline, from where the one before it ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cubic {
    pub(super) c1: DVec2,
    pub(super) c2: DVec2,
    pub(super) to: DVec2,
}

/// Times a curve is nudged closer to its points before it is split in two instead.
const NUDGES: usize = 4;

/// Cubics through `points` from the first to the last, each within `tolerance` of the points it
/// passes. The curve leaves the first point heading along `start` and reaches the last one
/// coming from `end` (a unit direction pointing back into the curve), so pieces fitted apart
/// join without a corner when their directions match.
pub(super) fn fit(points: &[DVec2], start: DVec2, end: DVec2, tolerance: f64) -> Vec<Cubic> {
    let mut out = Vec::new();
    if points.len() < 2 {
        return out;
    }
    let tolerance_sq = tolerance * tolerance;
    // Ranges still to fit, the next one on top; a stack, so a long outline cannot overflow.
    let mut todo = vec![(0, points.len() - 1, start, end)];
    while let Some((from, to, start, end)) = todo.pop() {
        let run = &points[from..=to];
        if run.len() == 2 {
            out.push(straight(run[0], run[1], start, end));
            continue;
        }
        let mut times = chord_times(run);
        let mut curve = least_squares(run, &times, start, end);
        let (mut worst, mut at) = farthest(run, &times, &curve);
        if worst > tolerance_sq && worst < tolerance_sq * 16.0 {
            for _ in 0..NUDGES {
                times = nudged(run, &times, &curve);
                curve = least_squares(run, &times, start, end);
                (worst, at) = farthest(run, &times, &curve);
                if worst <= tolerance_sq {
                    break;
                }
            }
        }
        if worst <= tolerance_sq && !bulges(run, &curve, tolerance_sq * 4.0) {
            out.push(curve);
            continue;
        }
        let at = at.clamp(1, run.len() - 2);
        let across = direction(run[at - 1] - run[at + 1]).unwrap_or(start);
        // The later half goes on the stack first, so the earlier one is fitted first.
        todo.push((from + at, to, -across, end));
        todo.push((from, from + at, start, across));
    }
    out
}

/// A unit vector along `v`; `None` for a vector too short to point anywhere.
pub(super) fn direction(v: DVec2) -> Option<DVec2> {
    let length = v.length();
    (length > 1e-9).then(|| v / length)
}

fn straight(a: DVec2, b: DVec2, start: DVec2, end: DVec2) -> Cubic {
    let third = a.distance(b) / 3.0;
    Cubic {
        c1: a + start * third,
        c2: b + end * third,
        to: b,
    }
}

/// Where along the curve each point sits, by distance along the points, from 0 to 1.
fn chord_times(run: &[DVec2]) -> Vec<f64> {
    let mut times = Vec::with_capacity(run.len());
    let mut total = 0.0;
    times.push(0.0);
    for pair in run.windows(2) {
        total += pair[0].distance(pair[1]);
        times.push(total);
    }
    if total > 0.0 {
        for t in &mut times {
            *t /= total;
        }
    }
    times
}

fn bernstein(t: f64) -> [f64; 4] {
    let u = 1.0 - t;
    [u * u * u, 3.0 * t * u * u, 3.0 * t * t * u, t * t * t]
}

fn at_time(from: DVec2, c: &Cubic, t: f64) -> DVec2 {
    let b = bernstein(t);
    from * b[0] + c.c1 * b[1] + c.c2 * b[2] + c.to * b[3]
}

/// The cubic from the first to the last of `run`, along the given directions, whose handles'
/// lengths put it closest to the points at `times`.
fn least_squares(run: &[DVec2], times: &[f64], start: DVec2, end: DVec2) -> Cubic {
    let (first, last) = (run[0], run[run.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in run.iter().zip(times) {
        let b = bernstein(t);
        let (a0, a1) = (start * b[1], end * b[2]);
        c00 += a0.dot(a0);
        c01 += a0.dot(a1);
        c11 += a1.dot(a1);
        let rest = *p - (first * (b[0] + b[1]) + last * (b[2] + b[3]));
        x0 += a0.dot(rest);
        x1 += a1.dot(rest);
    }
    let det = c00 * c11 - c01 * c01;
    let span = first.distance(last);
    let small = 1e-6 * span;
    let (mut left, mut right) = if det.abs() > 1e-12 {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    } else {
        (0.0, 0.0)
    };
    // A handle pointing backwards or far past the curve makes a loop: fall back to the even
    // thirds a straight piece has, and let the split do the rest.
    if left < small || right < small || left > span * 2.0 || right > span * 2.0 {
        left = span / 3.0;
        right = span / 3.0;
    }
    Cubic {
        c1: first + start * left,
        c2: last + end * right,
        to: last,
    }
}

/// The square of the farthest distance of a point from the curve, and which point.
fn farthest(run: &[DVec2], times: &[f64], curve: &Cubic) -> (f64, usize) {
    let mut worst = (0.0, run.len() / 2);
    for i in 1..run.len() - 1 {
        let d = at_time(run[0], curve, times[i]).distance_squared(run[i]);
        if d > worst.0 {
            worst = (d, i);
        }
    }
    worst
}

/// Places checked along a fitted curve for a bulge between its points.
const BULGE_CHECKS: usize = 16;

/// Whether `curve` strays farther than the square root of `limit` from every point of `run`
/// somewhere between them: a loop or a bulge its points alone do not show.
fn bulges(run: &[DVec2], curve: &Cubic, limit: f64) -> bool {
    (1..BULGE_CHECKS).any(|k| {
        let q = at_time(run[0], curve, k as f64 / BULGE_CHECKS as f64);
        run.windows(2).all(|w| near_segment(q, w[0], w[1]) > limit)
    })
}

/// The square of the distance from `q` to the segment from `a` to `b`.
fn near_segment(q: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let along = ab.length_squared();
    let t = if along > 0.0 {
        ((q - a).dot(ab) / along).clamp(0.0, 1.0)
    } else {
        0.0
    };
    q.distance_squared(a + ab * t)
}

/// `times` moved, by one Newton step each, to where the curve passes closest to each point.
fn nudged(run: &[DVec2], times: &[f64], c: &Cubic) -> Vec<f64> {
    let p0 = run[0];
    let d1 = [(c.c1 - p0) * 3.0, (c.c2 - c.c1) * 3.0, (c.to - c.c2) * 3.0];
    let d2 = [(d1[1] - d1[0]) * 2.0, (d1[2] - d1[1]) * 2.0];
    run.iter()
        .zip(times)
        .map(|(p, &t)| {
            let u = 1.0 - t;
            let q = at_time(p0, c, t) - *p;
            let q1 = d1[0] * (u * u) + d1[1] * (2.0 * u * t) + d1[2] * (t * t);
            let q2 = d2[0] * u + d2[1] * t;
            let bottom = q1.dot(q1) + q.dot(q2);
            if bottom.abs() < 1e-12 {
                t
            } else {
                (t - q.dot(q1) / bottom).clamp(0.0, 1.0)
            }
        })
        .collect()
}
