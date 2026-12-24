//! A path's subpaths as dense polylines measured by arc length. The outline and the places on a
//! stroke both read positions by `t`, the fraction of a subpath's length, so they agree.

use glamx::DVec2;

use crate::shape::PathSegment;
use crate::warp::flatten;

/// One subpath as points. A closed one has its closing edge from the last point back to the first.
pub(super) struct Sub {
    pub points: Vec<DVec2>,
    pub closed: bool,
    /// Arc length at each point, from 0.
    cum: Vec<f64>,
    pub length: f64,
}

/// The subpaths of `path` as measured polylines, without the zero-length ones; `None` when the
/// outline is too large to flatten (see `flare_document::warp`'s bound).
pub(super) fn subpaths(path: &[PathSegment]) -> Option<Vec<Sub>> {
    let lines = flatten(path).ok()?;
    Some(
        lines
            .into_iter()
            .filter_map(|line| {
                let mut points = line.points;
                if line.closed && points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                points.dedup();
                if points.len() < 2 {
                    return None;
                }
                let mut cum = Vec::with_capacity(points.len());
                let mut acc = 0.0;
                cum.push(0.0);
                for pair in points.windows(2) {
                    acc += (pair[1] - pair[0]).length();
                    cum.push(acc);
                }
                if line.closed {
                    acc += (points[0] - points[points.len() - 1]).length();
                }
                (acc > 1e-9 && acc.is_finite()).then_some(Sub {
                    points,
                    closed: line.closed,
                    cum,
                    length: acc,
                })
            })
            .collect(),
    )
}

impl Sub {
    /// The number of straight pieces: the edges between points, and the closing one if closed.
    pub fn segments(&self) -> usize {
        if self.closed {
            self.points.len()
        } else {
            self.points.len() - 1
        }
    }

    /// Piece `j` as `(from, to, arc length at its start, arc length at its end)`.
    pub fn segment(&self, j: usize) -> (DVec2, DVec2, f64, f64) {
        let n = self.points.len();
        let to = if j + 1 < n {
            self.points[j + 1]
        } else {
            self.points[0]
        };
        let end = if j + 1 < n {
            self.cum[j + 1]
        } else {
            self.length
        };
        (self.points[j], to, self.cum[j], end)
    }

    /// The point at arc length `s` and the unit direction of the piece it is on.
    pub fn at(&self, s: f64) -> (DVec2, DVec2) {
        let s = s.clamp(0.0, self.length);
        let j = self
            .cum
            .partition_point(|&c| c <= s)
            .saturating_sub(1)
            .min(self.segments() - 1);
        let (a, b, s0, s1) = self.segment(j);
        let len = s1 - s0;
        let u = if len > 0.0 {
            ((s - s0) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a.lerp(b, u), (b - a).normalize_or_zero())
    }
}

/// The left-hand unit normal of direction `d` on a y-down stage: for a direction to the right it
/// points up, which is the left of someone walking right on screen.
pub(super) fn left_normal(d: DVec2) -> DVec2 {
    DVec2::new(d.y, -d.x)
}
