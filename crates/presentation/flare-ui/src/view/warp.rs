//! Warping what was painted by a linear map (a turn, a mirror, a stretch or a slant) about a
//! pivot, as a symbol edited in place shows its instance's shape: the stage paints it upright and
//! square and each shape is then mapped in the paint list. Points move exactly; a rectangle
//! becomes the four-sided shape it maps to, an ellipse and text move and turn with the map, and
//! a circle (a handle's dot) only moves, so it stays round.

use std::sync::Arc;

use egui::epaint::{ClippedShape, PathShape, Shape};
use egui::layers::ShapeIdx;
use egui::{Context, LayerId, Pos2, Vec2};

/// A linear map of the plane, by its columns: where (1, 0) and (0, 1) go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    pub x: Vec2,
    pub y: Vec2,
}

impl Linear {
    pub const IDENTITY: Self = Self {
        x: Vec2::X,
        y: Vec2::Y,
    };

    /// Where `v` goes.
    pub fn apply(self, v: Vec2) -> Vec2 {
        self.x * v.x + self.y * v.y
    }

    /// Whether the map leaves everything where it is.
    pub fn is_identity(self) -> bool {
        (self.x - Vec2::X).length() < 1e-6 && (self.y - Vec2::Y).length() < 1e-6
    }

    /// How far the map turns the horizontal, in radians clockwise on screen.
    pub fn angle(self) -> f32 {
        self.x.y.atan2(self.x.x)
    }
}

/// Maps `shape` by `map` about `pivot`.
pub fn warp_shape(shape: &mut Shape, pivot: Pos2, map: Linear) {
    let warp = |p: &mut Pos2| *p = pivot + map.apply(*p - pivot);
    match shape {
        Shape::Noop | Shape::Callback(_) | Shape::Band(_) | Shape::Clear(_) => {}
        Shape::Vec(shapes) => {
            for s in shapes {
                warp_shape(s, pivot, map);
            }
        }
        Shape::Circle(c) => warp(&mut c.center),
        Shape::Ellipse(e) => {
            warp(&mut e.center);
            e.angle += map.angle();
        }
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(warp),
        Shape::Path(p) => p.points.iter_mut().for_each(warp),
        Shape::QuadraticBezier(b) => b.points.iter_mut().for_each(warp),
        Shape::CubicBezier(b) => b.points.iter_mut().for_each(warp),
        Shape::Rect(r) => {
            // Its corners, turned by its own angle about its center first, then mapped.
            let (center, half) = (r.rect.center(), r.rect.size() / 2.0);
            let turn = egui::emath::Rot2::from_angle(r.angle);
            let mut corners: Vec<Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .into_iter()
                .map(|(sx, sy)| center + turn * Vec2::new(sx * half.x, sy * half.y))
                .collect();
            corners.iter_mut().for_each(warp);
            *shape = Shape::Path(PathShape::convex_polygon(corners, r.fill, r.stroke));
        }
        Shape::Text(t) => {
            warp(&mut t.pos);
            t.angle += map.angle();
        }
        Shape::Mesh(mesh) => {
            for v in &mut Arc::make_mut(mesh).vertices {
                warp(&mut v.pos);
            }
        }
    }
}

/// Maps every shape painted on `layer` from `from` up to `to` by `map` about `pivot`.
pub fn warp_painted(
    ctx: &Context,
    layer: LayerId,
    (from, to): (ShapeIdx, ShapeIdx),
    pivot: Pos2,
    map: Linear,
) {
    if map.is_identity() || !pivot.is_finite() {
        return;
    }
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for i in from.0..to.0.min(list.next_idx().0) {
            list.mutate_shape(ShapeIdx(i), |c: &mut ClippedShape| {
                warp_shape(&mut c.shape, pivot, map);
            });
        }
    });
}

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "warp_tests.rs"]
mod tests;
