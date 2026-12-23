//! How a bend line turns at each of its points, as a pen path's anchors do: on its own, smoothly
//! (the default, a curve through the points), in a sharp corner with straight sides, or along
//! handles that can be dragged, kept in line (smooth) or each its own way (a cusp).

use glamx::DVec2;

/// How a bend line's curve passes one of its points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VertexKind {
    /// Smooth on its own: the curve through its neighbours, with no handles to drag.
    #[default]
    Auto,
    /// A sharp corner, straight on both sides.
    Corner,
    /// Smooth along handles that can be dragged: the two stay in one line, opposite.
    Smooth,
    /// A cusp: two handles, each its own way, so the curve turns sharply but stays curved.
    Cusp,
}

impl VertexKind {
    /// Every kind, in the order they are offered.
    pub const ALL: [Self; 4] = [Self::Auto, Self::Corner, Self::Smooth, Self::Cusp];

    /// Whether the point has handles to drag.
    pub fn has_handles(self) -> bool {
        matches!(self, Self::Smooth | Self::Cusp)
    }
}

/// One point of a bend line: its kind and, for [`VertexKind::Smooth`] and [`VertexKind::Cusp`],
/// its two handles, from the point to the control point before it (`handle_in`) and after it
/// (`handle_out`). The handles go with the point when it is moved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BendVertex {
    pub kind: VertexKind,
    pub handle_in: DVec2,
    pub handle_out: DVec2,
}

impl BendVertex {
    /// A vertex of `kind` with handles `handle_in` and `handle_out`.
    pub fn new(kind: VertexKind, handle_in: DVec2, handle_out: DVec2) -> Self {
        Self {
            kind,
            handle_in,
            handle_out,
        }
    }

    /// The same vertex `t` of the way to `other`: its handles in between, and its kind `other`'s
    /// at the end; on the way, the kind they share, or a cusp when only one of them has handles,
    /// so the handles can go from one to the other (give a point without handles the ones its
    /// curve shows first, see [`super::Bend::shown_vertices`]).
    #[must_use]
    pub fn between(self, other: Self, t: f64) -> Self {
        let kind = if t >= 1.0 || self.kind == other.kind {
            other.kind
        } else if self.kind.has_handles() || other.kind.has_handles() {
            VertexKind::Cusp
        } else {
            self.kind
        };
        Self {
            kind,
            handle_in: self.handle_in.lerp(other.handle_in, t),
            handle_out: self.handle_out.lerp(other.handle_out, t),
        }
    }

    pub(super) fn is_finite(&self) -> bool {
        self.handle_in.is_finite()
            && self.handle_out.is_finite()
            && self.handle_in.abs().max_element() <= super::MAX_COORDINATE
            && self.handle_out.abs().max_element() <= super::MAX_COORDINATE
    }
}

/// A cubic Bézier's point `t` (0 to 1) of the way along `c`.
pub(super) fn bezier(c: [DVec2; 4], t: f64) -> DVec2 {
    let u = 1.0 - t;
    c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t)
}
