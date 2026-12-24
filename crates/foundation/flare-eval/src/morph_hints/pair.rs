//! The pairing a hinted morph cuts and matches: the pieces between consecutive hints of two
//! contours correspond in order, and inside each pair of pieces anchors correspond by length.

use glamx::DVec2;

use super::{At, PARAM_EPS, nearest_on, piece_start};
use crate::morph::{Contour, MAX_SEGMENTS, split};

/// The longest run of `v` that strictly increases (indices into `v`, in order).
fn increasing_run(v: &[f64]) -> Vec<usize> {
    let n = v.len();
    let mut len = vec![1usize; n];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    for (i, &b) in v.iter().enumerate() {
        for (j, &a) in v.iter().enumerate().take(i) {
            let (Some(&lj), Some(&li)) = (len.get(j), len.get(i)) else {
                continue;
            };
            if a + PARAM_EPS < b && lj + 1 > li {
                if let Some(slot) = len.get_mut(i) {
                    *slot = lj + 1;
                }
                if let Some(slot) = prev.get_mut(i) {
                    *slot = Some(j);
                }
            }
        }
    }
    let mut end = (0..n).max_by_key(|&i| (len.get(i).copied().unwrap_or(0), std::cmp::Reverse(i)));
    let mut out = Vec::new();
    while let Some(i) = end {
        out.push(i);
        end = prev.get(i).copied().flatten();
    }
    out.reverse();
    out
}

/// The length of a cubic from `a`, close enough for the gentle pieces outlines are made of: the
/// mean of its chord and its control polygon.
fn approx_len(a: DVec2, g: &[DVec2; 3]) -> f64 {
    let poly = a.distance(g[0]) + g[0].distance(g[1]) + g[1].distance(g[2]);
    (poly + a.distance(g[2])) * 0.5
}

/// How far along `c` each anchor is, as a fraction of its length (0 first, 1 last). `None` for a
/// contour of no length.
fn fractions(c: &Contour) -> Option<Vec<f64>> {
    let mut acc = vec![0.0f64];
    let mut total = 0.0f64;
    for (i, g) in c.pieces.iter().enumerate() {
        total += approx_len(piece_start(c, i), g);
        acc.push(total);
    }
    if !(total > 1e-6 && total.is_finite()) {
        return None;
    }
    Some(acc.into_iter().map(|v| v / total).collect())
}

/// Cuts `c` at each place in `at`, so each becomes an anchor; returns their anchor indices
/// (anchor 0 is the start, anchor k ends piece k-1; on a closed contour the end is anchor 0).
fn cut(c: &mut Contour, at: &[At]) -> Vec<usize> {
    let n = c.pieces.len();
    let mut order: Vec<usize> = (0..at.len()).collect();
    let param = |i: usize| at.get(i).map_or(0.0, |p| p.param());
    order.sort_by(|&i, &j| param(i).total_cmp(&param(j)));
    let mut anchors = vec![0usize; at.len()];
    let mut pieces: Vec<[DVec2; 3]> = Vec::with_capacity(n + at.len());
    let mut next = order.iter().peekable();
    for (i, g) in c.pieces.iter().enumerate() {
        let mut a = piece_start(c, i);
        let mut cur = *g;
        // The part of the original piece already pushed, as a parameter.
        let mut done = 0.0f64;
        while let Some(&&h) = next.peek() {
            let Some(place) = at.get(h).filter(|p| p.piece.min(n.saturating_sub(1)) == i) else {
                break;
            };
            next.next();
            let t = place.t.clamp(0.0, 1.0);
            let local = if done >= 1.0 - PARAM_EPS {
                1.0
            } else {
                ((t - done) / (1.0 - done)).clamp(0.0, 1.0)
            };
            if local <= PARAM_EPS {
                if let Some(slot) = anchors.get_mut(h) {
                    *slot = pieces.len();
                }
            } else if local >= 1.0 - PARAM_EPS {
                // The end of this piece: the anchor after it.
                if let Some(slot) = anchors.get_mut(h) {
                    *slot = pieces.len() + 1;
                }
            } else {
                let (l, r) = split(a, cur, local);
                pieces.push(l);
                if let Some(slot) = anchors.get_mut(h) {
                    *slot = pieces.len();
                }
                a = l[2];
                cur = r;
                done = t;
            }
        }
        pieces.push(cur);
    }
    let m = pieces.len();
    c.pieces = pieces;
    for a in &mut anchors {
        if c.closed && *a >= m {
            *a = 0;
        }
        *a = (*a).min(m);
    }
    anchors
}

/// The pieces of `c` from anchor `from` to anchor `to`, as an open contour.
fn piece(c: &Contour, from: usize, to: usize) -> Contour {
    Contour {
        start: piece_start(c, from),
        pieces: c
            .pieces
            .get(from..to)
            .map(<[[DVec2; 3]]>::to_vec)
            .unwrap_or_default(),
        closed: false,
    }
}

/// A contour of `n` zero-length pieces at `p`, as an open contour shaped like `like`.
fn point_like(p: DVec2, like: &Contour) -> Contour {
    Contour {
        start: p,
        pieces: vec![[p; 3]; like.pieces.len().max(1)],
        closed: false,
    }
}

/// Adds anchors to `c` (whose anchors sit at the fractions `own`) at the fractions in `other`
/// it does not have yet.
fn cut_at_fractions(c: &mut Contour, own: &[f64], other: &[f64]) {
    const SAME: f64 = 1e-4;
    let mut at = Vec::new();
    for &f in other {
        if own.iter().any(|&g| (g - f).abs() <= SAME) {
            continue;
        }
        // The piece it falls in, and how far into it (by length, taken as linear in t).
        let Some(i) = own.windows(2).position(|w| f > w[0] && f < w[1]) else {
            continue;
        };
        let (Some(&lo), Some(&hi)) = (own.get(i), own.get(i + 1)) else {
            continue;
        };
        at.push(At {
            piece: i,
            t: ((f - lo) / (hi - lo).max(1e-9)).clamp(0.0, 1.0),
        });
    }
    if !at.is_empty() {
        cut(c, &at);
    }
}

/// Splits the longest pieces (by control polygon) until there are `n`.
fn subdivide(c: &mut Contour, n: usize) {
    let n = n.min(MAX_SEGMENTS);
    while c.pieces.len() < n {
        let mut best = (0usize, -1.0f64);
        let mut prev = c.start;
        for (i, g) in c.pieces.iter().enumerate() {
            let len = prev.distance(g[0]) + g[0].distance(g[1]) + g[1].distance(g[2]);
            if len > best.1 {
                best = (i, len);
            }
            prev = g[2];
        }
        let i = best.0;
        let start = piece_start(c, i);
        let Some(p) = c.pieces.get(i).copied() else {
            return;
        };
        let (l, r) = split(start, p, 0.5);
        if let Some(slot) = c.pieces.get_mut(i) {
            *slot = l;
        }
        c.pieces.insert(i + 1, r);
    }
}

/// The closed contour started at anchor `k` (anchor 0 is the start, anchor i ends piece i-1).
fn rotate(c: &Contour, k: usize) -> Contour {
    let n = c.pieces.len();
    if n == 0 || k.is_multiple_of(n) {
        return c.clone();
    }
    let k = k % n;
    let start = c.pieces.get(k - 1).map_or(c.start, |g| g[2]);
    let mut pieces = c.pieces.get(k..).unwrap_or(&[]).to_vec();
    pieces.extend_from_slice(c.pieces.get(..k).unwrap_or(&[]));
    Contour {
        start,
        pieces,
        closed: true,
    }
}

/// Two open contours made compatible so that each hint's two places meet: both are cut at the
/// hinted places, and the pieces between consecutive hints correspond in order. `None` when no
/// hint survives.
pub(super) fn hinted_pair(
    x: &Contour,
    y: &Contour,
    hints: &[(DVec2, DVec2)],
) -> Option<(Contour, Contour)> {
    let mut placed: Vec<(At, At)> = hints
        .iter()
        .filter_map(|&(p, q)| Some((nearest_on(x, p)?.0, nearest_on(y, q)?.0)))
        .collect();
    if placed.is_empty() {
        return None;
    }
    placed.sort_by(|a, b| a.0.param().total_cmp(&b.0.param()));
    placed.dedup_by(|b, a| (b.0.param() - a.0.param()).abs() <= PARAM_EPS);
    let closed = x.closed && y.closed;
    let ny = y.pieces.len() as f64;
    // On a loop the order counts from the first hint, wrapping round.
    let y0 = placed.first().map_or(0.0, |h| h.1.param());
    let key: Vec<f64> = placed
        .iter()
        .map(|h| {
            if closed {
                (h.1.param() - y0).rem_euclid(ny.max(1.0))
            } else {
                h.1.param()
            }
        })
        .collect();
    let keep: Vec<(At, At)> = if closed {
        // The first hint anchors the loop; the rest keep the longest run in order after it.
        let rest: Vec<usize> = (1..key.len())
            .filter(|&i| {
                key.get(i)
                    .is_some_and(|&k| k > PARAM_EPS && k < ny - PARAM_EPS)
            })
            .collect();
        let run = increasing_run(
            &rest
                .iter()
                .filter_map(|&i| key.get(i).copied())
                .collect::<Vec<_>>(),
        );
        std::iter::once(0)
            .chain(run.into_iter().filter_map(|r| rest.get(r).copied()))
            .filter_map(|i| placed.get(i).copied())
            .collect()
    } else {
        increasing_run(&key)
            .into_iter()
            .filter_map(|i| placed.get(i).copied())
            .collect()
    };
    let (mut x, mut y) = (x.clone(), y.clone());
    let mut ax = cut(&mut x, &keep.iter().map(|h| h.0).collect::<Vec<_>>());
    let mut ay = cut(&mut y, &keep.iter().map(|h| h.1).collect::<Vec<_>>());
    if closed {
        // Both loops start at the first hint.
        let (rx, ry) = (
            ax.first().copied().unwrap_or(0),
            ay.first().copied().unwrap_or(0),
        );
        let (nx, ny) = (x.pieces.len().max(1), y.pieces.len().max(1));
        x = rotate(&x, rx);
        y = rotate(&y, ry);
        ax.iter_mut().for_each(|a| *a = (*a + nx - rx % nx) % nx);
        ay.iter_mut().for_each(|a| *a = (*a + ny - ry % ny) % ny);
    }
    // Piece boundaries: the hints in order, from the start to the end.
    let bounds = |a: &[usize], n: usize| -> Vec<usize> {
        let mut b: Vec<usize> = if closed {
            a.to_vec()
        } else {
            std::iter::once(0).chain(a.iter().copied()).collect()
        };
        b.push(n);
        b
    };
    let (bx, by) = (bounds(&ax, x.pieces.len()), bounds(&ay, y.pieces.len()));
    if bx.windows(2).any(|w| w[0] > w[1]) || by.windows(2).any(|w| w[0] > w[1]) {
        return None; // rounding put two hints out of order: morph the usual way
    }
    let mut ox = Contour {
        start: x.start,
        pieces: Vec::new(),
        closed: x.closed,
    };
    let mut oy = Contour {
        start: y.start,
        pieces: Vec::new(),
        closed: y.closed,
    };
    for (wx, wy) in bx.windows(2).zip(by.windows(2)) {
        let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) =
            (wx.first(), wx.get(1), wy.first(), wy.get(1))
        else {
            continue;
        };
        let (mut px, mut py) = (piece(&x, x0, x1), piece(&y, y0, y1));
        if px.pieces.is_empty() && py.pieces.is_empty() {
            continue;
        }
        // A hint on an end point leaves an empty piece: it stays a point while the other moves.
        if px.pieces.is_empty() {
            px = point_like(px.start, &py);
        }
        if py.pieces.is_empty() {
            py = point_like(py.start, &px);
        }
        if ox.pieces.len() + px.pieces.len() + py.pieces.len() > MAX_SEGMENTS {
            return None;
        }
        // Points correspond by how far along the piece they are: each piece gets the other's
        // anchors at the same fractions of its length.
        if let (Some(fx), Some(fy)) = (fractions(&px), fractions(&py)) {
            cut_at_fractions(&mut px, &fx, &fy);
            cut_at_fractions(&mut py, &fy, &fx);
        }
        let n = px.pieces.len().max(py.pieces.len());
        subdivide(&mut px, n);
        subdivide(&mut py, n);
        if px.pieces.len() != py.pieces.len() {
            return None;
        }
        ox.pieces.extend(px.pieces);
        oy.pieces.extend(py.pieces);
    }
    if ox.pieces.is_empty() {
        return None;
    }
    Some((ox, oy))
}
