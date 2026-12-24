//! Rectangle and Oval Primitives: shapes that remember what they were drawn with, so each corner's
//! radius, and an oval's start and end angles and inner radius, stay editable afterwards.
//!
//! A primitive's outline is exactly what its parameters draw ([`Primitive::outline`]), centred
//! on the origin. The parameters ride along on the [`Shape`]; nothing else reads them. They are
//! *live* only while the shape's outline is still the one they draw, at some placement: a move,
//! scale, turn or shear rewrites the points and the placement follows them ([`fit`]), while a
//! moved point, a smoothed or bent outline, or a broken-apart one is no longer any primitive and
//! is an ordinary shape. So every renderer, exporter and tween reads the outline as it always did.

mod outline;
#[cfg(test)]
mod tests;

use flare_core::DocumentPoint;
use glamx::{DAffine2, DVec2};

use crate::shape::{PathSegment, Shape};

/// The largest side or radius a primitive takes, in document units.
pub const MAX_SIDE: f64 = 1_000_000.0;
/// The largest share of the radius an oval's hole takes.
pub const MAX_INNER: f64 = 0.99;

/// What a primitive was drawn with. Sizes and radii are in document units; the outline is centred
/// on the origin until it is placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Primitive {
    /// A rectangle with a radius for each corner, clockwise from the top-left. A negative radius
    /// turns the corner inwards. Each radius is held to half the shorter side.
    Rect { w: f64, h: f64, radii: [f64; 4] },
    /// The part of an oval from `start` to `end` degrees (clockwise on the screen from three
    /// o'clock; equal angles: the whole oval), with a hole of `inner` (a share of the radius,
    /// 0 to [`MAX_INNER`]). `closed` joins a part's ends through the centre or along the hole;
    /// otherwise the part is an open arc, which has no fill.
    Oval {
        w: f64,
        h: f64,
        start: f64,
        end: f64,
        inner: f64,
        closed: bool,
    },
}

impl Primitive {
    /// The parameters with every number finite and in its range. What a file or a caller gave is
    /// held to the range, never trusted.
    #[must_use]
    pub fn sanitized(self) -> Primitive {
        let side = |v: f64| {
            if v.is_finite() {
                v.abs().min(MAX_SIDE)
            } else {
                0.0
            }
        };
        let angle = |v: f64| {
            if v.is_finite() {
                v.rem_euclid(360.0)
            } else {
                0.0
            }
        };
        match self {
            Primitive::Rect { w, h, radii } => {
                let (w, h) = (side(w), side(h));
                let most = w.min(h) * 0.5;
                Primitive::Rect {
                    w,
                    h,
                    radii: radii.map(|r| {
                        if r.is_finite() {
                            r.clamp(-most, most)
                        } else {
                            0.0
                        }
                    }),
                }
            }
            Primitive::Oval {
                w,
                h,
                start,
                end,
                inner,
                closed,
            } => Primitive::Oval {
                w: side(w),
                h: side(h),
                start: angle(start),
                end: angle(end),
                inner: if inner.is_finite() {
                    inner.clamp(0.0, MAX_INNER)
                } else {
                    0.0
                },
                closed,
            },
        }
    }

    /// The width and height.
    #[must_use]
    pub fn size(&self) -> (f64, f64) {
        match *self {
            Primitive::Rect { w, h, .. } | Primitive::Oval { w, h, .. } => (w, h),
        }
    }

    /// Whether the outline is an open arc: an oval part that is not closed. An open outline has
    /// no fill.
    #[must_use]
    pub fn is_open(&self) -> bool {
        match *self {
            Primitive::Rect { .. } => false,
            Primitive::Oval {
                start, end, closed, ..
            } => !closed && (1e-3..=360.0 - 1e-3).contains(&(end - start).rem_euclid(360.0)),
        }
    }

    /// The outline the parameters draw, centred on the origin. `None` only when a number cannot be
    /// a point, which [`sanitized`](Self::sanitized) rules out.
    #[must_use]
    pub fn outline(&self) -> Option<Vec<PathSegment>> {
        match self.sanitized() {
            Primitive::Rect { w, h, radii } => outline::corner_rect(w, h, radii),
            Primitive::Oval {
                w,
                h,
                start,
                end,
                inner,
                closed,
            } => outline::oval_part(w * 0.5, h * 0.5, start, end, inner, closed),
        }
    }
}

/// The placement that maps `canonical` (a primitive's outline on the origin) to `path`, when
/// `path` is that outline moved, scaled, turned or sheared, with the same segments in the same
/// order. The placement is fitted from three points and then every point is checked, so a path
/// edited by a single point is no primitive. `None` otherwise.
#[must_use]
pub fn fit(canonical: &[PathSegment], path: &[PathSegment]) -> Option<DAffine2> {
    if canonical.len() != path.len() || canonical.len() < 2 {
        return None;
    }
    let same = |a: &PathSegment, b: &PathSegment| {
        matches!(
            (a, b),
            (PathSegment::MoveTo(_), PathSegment::MoveTo(_))
                | (PathSegment::LineTo(_), PathSegment::LineTo(_))
                | (PathSegment::CubicTo(..), PathSegment::CubicTo(..))
                | (PathSegment::Close, PathSegment::Close)
        )
    };
    if !canonical.iter().zip(path).all(|(a, b)| same(a, b)) {
        return None;
    }
    let cp = points(canonical);
    let pp = points(path);
    let scale = 1.0
        + cp.iter()
            .chain(&pp)
            .map(|p| p.x.abs().max(p.y.abs()))
            .fold(0.0, f64::max);
    // Three points that do not lie on one line fix the placement.
    let c0 = *cp.first()?;
    let i1 = cp.iter().position(|p| p.distance(c0) > 1e-9 * scale)?;
    let u1 = cp[i1] - c0;
    let i2 = cp
        .iter()
        .position(|p| u1.perp_dot(*p - c0).abs() > 1e-9 * scale * u1.length())?;
    let (u2, v1, v2) = (cp[i2] - c0, pp[i1] - pp[0], pp[i2] - pp[0]);
    let det = u1.perp_dot(u2);
    if det.abs() <= 1e-12 * u1.length() * u2.length() {
        return None;
    }
    // The linear part maps u1 to v1 and u2 to v2; the x and y axes are their combinations.
    let (ex, ey) = ((u2.y * v1 - u1.y * v2) / det, (u1.x * v2 - u2.x * v1) / det);
    let translation = pp[0] - (ex * c0.x + ey * c0.y);
    let placement =
        DAffine2::from_cols_array(&[ex.x, ex.y, ey.x, ey.y, translation.x, translation.y]);
    let tolerance = 1e-6 * scale;
    cp.iter()
        .zip(&pp)
        .all(|(c, p)| placement.transform_point2(*c).distance(*p) <= tolerance)
        .then_some(placement)
}

/// The points of a path, in order (a close has none).
fn points(path: &[PathSegment]) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(path.len() * 3);
    for segment in path {
        match segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => out.push(p.as_vec()),
            PathSegment::CubicTo(a, b, p) => {
                out.extend([a.as_vec(), b.as_vec(), p.as_vec()]);
            }
            PathSegment::Close => {}
        }
    }
    out
}

/// `segments` moved by `placement`, or `None` when a point is no longer finite.
#[must_use]
pub fn place(segments: &[PathSegment], placement: DAffine2) -> Option<Vec<PathSegment>> {
    let at = |p: DocumentPoint| {
        let q = placement.transform_point2(p.as_vec());
        DocumentPoint::new(q.x, q.y).ok()
    };
    segments
        .iter()
        .map(|segment| {
            Some(match segment {
                PathSegment::MoveTo(p) => PathSegment::MoveTo(at(*p)?),
                PathSegment::LineTo(p) => PathSegment::LineTo(at(*p)?),
                PathSegment::CubicTo(a, b, p) => PathSegment::CubicTo(at(*a)?, at(*b)?, at(*p)?),
                PathSegment::Close => PathSegment::Close,
            })
        })
        .collect()
}

impl Shape {
    /// This shape as the primitive `primitive` draws, at the placement its outline has now. The
    /// caller gives the outline with it; see the Rectangle and Oval tools.
    #[must_use]
    pub fn with_primitive(mut self, primitive: Primitive) -> Self {
        self.primitive = Some(Box::new(primitive.sanitized()));
        self
    }

    /// This shape with no primitive parameters: an ordinary shape.
    #[must_use]
    pub fn without_primitive(mut self) -> Self {
        self.primitive = None;
        self
    }

    /// The parameters this shape was last drawn with, live or not. Use
    /// [`live_primitive`](Self::live_primitive) to know whether they still describe the outline.
    #[must_use]
    pub fn primitive_params(&self) -> Option<&Primitive> {
        self.primitive.as_deref()
    }

    /// The primitive this shape is, when its outline still is the one its parameters draw.
    #[must_use]
    pub fn live_primitive(&self) -> Option<Primitive> {
        self.primitive_frame().map(|(primitive, _)| primitive)
    }

    /// The live primitive and the placement that maps its outline on the origin to the shape's
    /// own outline. A shape edited away from its primitive has none.
    #[must_use]
    pub fn primitive_frame(&self) -> Option<(Primitive, DAffine2)> {
        // A merged drawing is not a drawing object, and an Asset Warp bends the outline the
        // parameters do not describe; neither is a primitive any more (as in AniCraft).
        if self.is_merged() || self.warp().is_some() {
            return None;
        }
        let primitive = self.primitive.as_deref()?.sanitized();
        let canonical = primitive.outline()?;
        let placement = fit(&canonical, self.path())?;
        Some((primitive, placement))
    }
}
