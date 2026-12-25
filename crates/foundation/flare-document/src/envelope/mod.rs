//! Envelope and Distort: a bicubic Bézier patch of 4 × 4 control points laid over a rest
//! rectangle, which bends the outlines of the shapes it is put on (Animate's Free Transform
//! modes). A point `(u, v)` of the rectangle goes to `Σ Bᵢ(u) Bⱼ(v) Pᵢⱼ`, so at rest the patch is
//! the identity. Distort is the same patch with its control points on the bilinear surface
//! through four corners, so its sides stay straight.
//!
//! The patch is baked into the outlines (see [`bend`]): the shapes stay ordinary paths, and the
//! rest rectangle and mesh are kept by the editing session that made them, not in the document.
//! The geometry is in f64, as the rest of the document's geometry is.

mod bend;
#[cfg(test)]
mod tests;

pub use bend::{MAX_BENT_SEGMENTS, bend_path, outline_bounds};

use glamx::{DAffine2, DVec2};

/// The control points of a patch, row by row from the top-left (`mesh[4 * row + column]`).
pub type Mesh = [DVec2; 16];

/// The rectangle a patch is laid over, in the same space as the outlines it bends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: DVec2,
    pub max: DVec2,
}

impl Bounds {
    pub fn new(min: DVec2, max: DVec2) -> Self {
        Self { min, max }
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    /// The rectangle widened to at least a unit each way, so a straight shape still has room
    /// for a patch to bend it.
    #[must_use]
    pub fn padded(self) -> Self {
        let pad = |lo: f64, hi: f64| {
            if hi - lo < 1.0 {
                ((lo + hi) * 0.5 - 0.5, (lo + hi) * 0.5 + 0.5)
            } else {
                (lo, hi)
            }
        };
        let (x0, x1) = pad(self.min.x, self.max.x);
        let (y0, y1) = pad(self.min.y, self.max.y);
        Self::new(DVec2::new(x0, y0), DVec2::new(x1, y1))
    }
}

/// The indices of the boundary handles, clockwise from the top-left corner: the corners and the
/// two tangent points of each side. The inner four follow them ([`coons_interior`]).
pub const BOUNDARY: [usize; 12] = [0, 1, 2, 3, 7, 11, 15, 14, 13, 12, 8, 4];
/// The corners, clockwise from the top-left.
pub const CORNERS: [usize; 4] = [0, 3, 15, 12];

/// The mesh that leaves everything where it is: control points evenly spread over `rest`.
pub fn rest_mesh(rest: &Bounds) -> Mesh {
    let mut m = [DVec2::ZERO; 16];
    for (k, p) in m.iter_mut().enumerate() {
        let (i, j) = ((k % 4) as f64, (k / 4) as f64);
        *p = DVec2::new(
            rest.min.x + rest.width() * i / 3.0,
            rest.min.y + rest.height() * j / 3.0,
        );
    }
    m
}

/// Sets the four inner control points from the boundary, as a bicubic Coons patch does: the
/// sides bend the inside smoothly, and a rest boundary gives the rest interior.
pub fn coons_interior(m: &mut Mesh) {
    let p = |r: usize, c: usize| m[4 * r + c];
    let blend = |a: DVec2, b: DVec2, c: DVec2, d: DVec2, e: DVec2, f: DVec2, g: DVec2, h: DVec2| {
        (a * -4.0 + (b + c) * 6.0 - (d + e) * 2.0 + (f + g) * 3.0 - h) * (1.0 / 9.0)
    };
    let p11 = blend(
        p(0, 0),
        p(0, 1),
        p(1, 0),
        p(0, 3),
        p(3, 0),
        p(3, 1),
        p(1, 3),
        p(3, 3),
    );
    let p12 = blend(
        p(0, 3),
        p(0, 2),
        p(1, 3),
        p(0, 0),
        p(3, 3),
        p(3, 2),
        p(1, 0),
        p(3, 0),
    );
    let p21 = blend(
        p(3, 0),
        p(3, 1),
        p(2, 0),
        p(3, 3),
        p(0, 0),
        p(0, 1),
        p(2, 3),
        p(0, 3),
    );
    let p22 = blend(
        p(3, 3),
        p(3, 2),
        p(2, 3),
        p(3, 0),
        p(0, 3),
        p(0, 2),
        p(2, 0),
        p(0, 0),
    );
    m[5] = p11;
    m[6] = p12;
    m[9] = p21;
    m[10] = p22;
}

/// The mesh whose sides are the straight lines between `corners` (clockwise from the top-left):
/// its control points lie evenly on the bilinear surface through them, so every point keeps its
/// share of the way across and down the rest rectangle.
pub fn quad_mesh(corners: &[DVec2; 4]) -> Mesh {
    let [tl, tr, br, bl] = *corners;
    let mut m = [DVec2::ZERO; 16];
    for (k, p) in m.iter_mut().enumerate() {
        let (u, v) = ((k % 4) as f64 / 3.0, (k / 4) as f64 / 3.0);
        *p = tl.lerp(tr, u).lerp(bl.lerp(br, u), v);
    }
    m
}

/// The four corners of a mesh, clockwise from the top-left.
pub fn corners(mesh: &Mesh) -> [DVec2; 4] {
    CORNERS.map(|i| mesh[i])
}

/// The frame's four corners of a rest rectangle, clockwise from the top-left.
pub fn frame_of(rest: &Bounds) -> [DVec2; 4] {
    [
        rest.min,
        DVec2::new(rest.max.x, rest.min.y),
        rest.max,
        DVec2::new(rest.min.x, rest.max.y),
    ]
}

/// The affine map that takes `rest` onto the quad `corners`, when the quad is a parallelogram
/// (its opposite sides equal, within `tol`). Any other quad bends what it distorts, and no
/// matrix does that.
pub fn quad_affine(rest: &Bounds, corners: &[DVec2; 4], tol: f64) -> Option<DAffine2> {
    let [tl, tr, br, bl] = *corners;
    let (w, h) = (rest.width(), rest.height());
    if !(w > 1e-9 && h > 1e-9) || !corners.iter().all(|p| p.is_finite()) {
        return None;
    }
    if (tl + br).distance(tr + bl) > tol {
        return None;
    }
    let x_axis = (tr - tl) / w;
    let y_axis = (bl - tl) / h;
    // Rest's own corner goes to tl: a translation, the axes, then the rest's origin back to 0.
    Some(DAffine2::from_cols(x_axis, y_axis, tl) * DAffine2::from_translation(-rest.min))
}

/// Where the patch puts `p` (a point of the plane of `rest`; outside the rectangle the
/// polynomial carries on).
pub fn map(mesh: &Mesh, rest: &Bounds, p: DVec2) -> DVec2 {
    let (w, h) = (rest.width(), rest.height());
    if !(w > 1e-9 && h > 1e-9) {
        return p;
    }
    let u = (p.x - rest.min.x) / w;
    let v = (p.y - rest.min.y) / h;
    let (bu, bv) = (bernstein(u), bernstein(v));
    let mut out = DVec2::ZERO;
    for (k, q) in mesh.iter().enumerate() {
        out += *q * (bu[k % 4] * bv[k / 4]);
    }
    out
}

/// The Bernstein polynomials of degree 3 at `t`.
pub(crate) fn bernstein(t: f64) -> [f64; 4] {
    let u = 1.0 - t;
    [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]
}

/// Whether every control point is finite and the rest rectangle has an area.
pub fn valid(mesh: &Mesh, rest: &Bounds) -> bool {
    mesh.iter().all(|p| p.is_finite())
        && rest.min.is_finite()
        && rest.max.is_finite()
        && rest.width() > 1e-6
        && rest.height() > 1e-6
}

/// Moves control point `index` by `d` from `start` (a corner takes its two tangents with it; a
/// boundary handle bends the inside with it, as a Coons patch does). Out of range is `start`.
pub fn moved(start: &Mesh, index: usize, d: DVec2) -> Mesh {
    let mut m = *start;
    let mut grip = vec![index];
    if CORNERS.contains(&index) {
        grip.extend(tangents(index));
    }
    grip.sort_unstable();
    grip.dedup();
    for i in grip {
        if let Some(slot) = m.get_mut(i) {
            *slot = start[i] + d;
        }
    }
    if BOUNDARY.contains(&index) {
        coons_interior(&mut m);
    }
    m
}

/// The tangent handles beside corner `i`.
fn tangents(i: usize) -> [usize; 2] {
    match i {
        0 => [1, 4],
        3 => [2, 7],
        15 => [11, 14],
        12 => [8, 13],
        _ => [i, i],
    }
}

/// The frame of a distortion with handle `index` moved by `d`. Handles 0 to 3 are the corners:
/// alone, the corner moves; with `taper`, the corner beside it along the drag's main direction
/// moves the other way by as much, so the frame narrows or widens without changing its size.
/// Handles 4 to 7 are the middles of the top, right, bottom and left sides, and move both of
/// their corners. Any other index gives `start` back.
pub fn distort_moved(start: &[DVec2; 4], index: usize, d: DVec2, taper: bool) -> [DVec2; 4] {
    let mut f = *start;
    if index >= 8 {
        return f;
    }
    if index >= 4 {
        let k = index - 4;
        f[k] = start[k] + d;
        f[(k + 1) % 4] = start[(k + 1) % 4] + d;
        return f;
    }
    if !taper {
        f[index] = start[index] + d;
        return f;
    }
    // Top-left and top-right share the top side, and so on: across for a level drag, the corner
    // above or below for an upright one.
    let level = d.x.abs() >= d.y.abs();
    let by = if level {
        DVec2::new(d.x, 0.0)
    } else {
        DVec2::new(0.0, d.y)
    };
    let partner = match (index, level) {
        (0, true) | (2, false) => 1,
        (1, true) | (3, false) => 0,
        (2, true) | (0, false) => 3,
        _ => 2,
    };
    f[index] = start[index] + by;
    f[partner] = start[partner] - by;
    f
}

/// Where distortion handle `i` is (see [`distort_moved`]): a corner, or the middle of a side.
pub fn distort_handle(frame: &[DVec2; 4], i: usize) -> DVec2 {
    let at = |k: usize| frame[k % 4];
    if i < 4 {
        at(i)
    } else {
        at(i - 4).lerp(at(i - 3), 0.5)
    }
}
