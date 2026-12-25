//! Bending an outline by a patch. A straight segment stays a straight line while the patch is
//! affine over it. A curve maps to a curve of higher degree, so it is approximated: each piece is
//! cut in halves until the cubic through its mapped control points is within the tolerance of the
//! true image at its quarter points.

use glamx::DVec2;

use super::{Bounds, Mesh, map};
use crate::shape::PathSegment;
use flare_core::DocumentPoint;

/// Most times a piece of a curve is halved.
const MAX_DEPTH: u32 = 10;
/// Most segments a bent outline may have; beyond it [`bend_path`] declines (the shape is then
/// left as it was, and the edit that asked for the bend is refused).
pub const MAX_BENT_SEGMENTS: usize = 200_000;

type Cubic = [DVec2; 4];

fn line(a: DVec2, b: DVec2) -> Cubic {
    [a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b]
}

fn cubic_at(c: &Cubic, t: f64) -> DVec2 {
    let u = 1.0 - t;
    c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t)
}

fn split(c: &Cubic) -> (Cubic, Cubic) {
    let (ab, bc, cd) = (
        c[0].lerp(c[1], 0.5),
        c[1].lerp(c[2], 0.5),
        c[2].lerp(c[3], 0.5),
    );
    let (abc, bcd) = (ab.lerp(bc, 0.5), bc.lerp(cd, 0.5));
    let m = abc.lerp(bcd, 0.5);
    ([c[0], ab, abc, m], [m, bcd, cd, c[3]])
}

fn point(v: DVec2) -> Option<DocumentPoint> {
    DocumentPoint::new(v.x, v.y).ok()
}

/// The tight bounds of an outline (curves are sampled, not taken by their control points).
/// `None` for an outline with no points.
pub fn outline_bounds(path: &[PathSegment]) -> Option<Bounds> {
    let mut bounds: Option<(DVec2, DVec2)> = None;
    let mut add = |v: DVec2| {
        bounds = Some(match bounds {
            None => (v, v),
            Some((lo, hi)) => (lo.min(v), hi.max(v)),
        });
    };
    let mut cur = DVec2::ZERO;
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => {
                cur = p.as_vec();
                add(cur);
            }
            PathSegment::CubicTo(a, b, p) => {
                let c = [cur, a.as_vec(), b.as_vec(), p.as_vec()];
                for k in 0..=16 {
                    add(cubic_at(&c, f64::from(k) / 16.0));
                }
                cur = p.as_vec();
            }
            PathSegment::Close => {}
        }
    }
    bounds.map(|(lo, hi)| Bounds::new(lo, hi))
}

struct Bender<'a> {
    mesh: &'a Mesh,
    rest: &'a Bounds,
    tol: f64,
    out: Vec<PathSegment>,
}

impl Bender<'_> {
    fn map(&self, p: DVec2) -> DVec2 {
        map(self.mesh, self.rest, p)
    }

    /// Whether the line `c` stays straight under the patch: its image's quarter points lie on the
    /// chord between its mapped ends, within the tolerance.
    fn stays_straight(&self, c: &Cubic) -> bool {
        let (a, b) = (self.map(c[0]), self.map(c[3]));
        [0.25, 0.5, 0.75]
            .iter()
            .all(|&t| self.map(cubic_at(c, t)).distance(a.lerp(b, t)) <= self.tol)
    }

    /// One piece of the outline, bent and appended. `straight` when it is a line.
    fn segment(&mut self, c: &Cubic, straight: bool, depth: u32) -> Option<()> {
        let m = c.map(|p| self.map(p));
        if straight && self.stays_straight(c) {
            self.out.push(PathSegment::LineTo(point(m[3])?));
            return Some(());
        }
        let err = [0.25, 0.5, 0.75]
            .iter()
            .map(|&t| self.map(cubic_at(c, t)).distance(cubic_at(&m, t)))
            .fold(0.0f64, f64::max);
        if err <= self.tol || depth >= MAX_DEPTH || self.out.len() > MAX_BENT_SEGMENTS {
            self.out.push(PathSegment::CubicTo(
                point(m[1])?,
                point(m[2])?,
                point(m[3])?,
            ));
            return Some(());
        }
        let (a, b) = split(c);
        self.segment(&a, false, depth + 1)?;
        self.segment(&b, false, depth + 1)
    }
}

/// `path` bent by the patch, within `tolerance` (in the same units). `None` when the mesh is not
/// valid, a point is not finite, or the bent outline would be larger than [`MAX_BENT_SEGMENTS`].
pub fn bend_path(
    path: &[PathSegment],
    mesh: &Mesh,
    rest: &Bounds,
    tolerance: f64,
) -> Option<Vec<PathSegment>> {
    if !super::valid(mesh, rest) {
        return None;
    }
    let tol = if tolerance.is_finite() {
        tolerance.max(1e-4)
    } else {
        0.05
    };
    let mut bender = Bender {
        mesh,
        rest,
        tol,
        out: Vec::with_capacity(path.len()),
    };
    let (mut start, mut cur) = (DVec2::ZERO, DVec2::ZERO);
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) => {
                let p = p.as_vec();
                let at = point(bender.map(p))?;
                bender.out.push(PathSegment::MoveTo(at));
                start = p;
                cur = p;
            }
            PathSegment::LineTo(p) => {
                let p = p.as_vec();
                bender.segment(&line(cur, p), true, 0)?;
                cur = p;
            }
            PathSegment::CubicTo(a, b, p) => {
                let p = p.as_vec();
                bender.segment(&[cur, a.as_vec(), b.as_vec(), p], false, 0)?;
                cur = p;
            }
            PathSegment::Close => {
                // The closing edge bends too: when it no longer is straight, it is drawn first.
                if cur != start && !bender.stays_straight(&line(cur, start)) {
                    bender.segment(&line(cur, start), true, 0)?;
                }
                bender.out.push(PathSegment::Close);
                cur = start;
            }
        }
        if bender.out.len() > MAX_BENT_SEGMENTS {
            return None;
        }
    }
    Some(bender.out)
}
