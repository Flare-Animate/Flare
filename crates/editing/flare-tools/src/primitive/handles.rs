//! The handles a live primitive shows on the stage, and the drag that moves one. A Rectangle has
//! a handle on each corner, which moves along the diagonal to set that corner's radius; an Oval has
//! one on each end of its arc, which sets the angle, and one on the hole, which sets the inner
//! radius. The points are worked out in the outline's own frame and placed by the outline's
//! placement, so a handle stays on its corner or arc however the primitive was moved or turned.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Document, PathSegment, Primitive};
use glamx::{DAffine2, DVec2};

use super::{Change, PrimitiveError, apply, primitive_at};
use crate::common::SpanRef;

/// Which part of a primitive a handle sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// A Rectangle's corner: 0 top-left, 1 top-right, 2 bottom-right, 3 bottom-left.
    Corner(u8),
    /// An Oval's start angle.
    Start,
    /// An Oval's end angle.
    End,
    /// An Oval's inner radius.
    Inner,
}

/// A handle and where it is on the stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandlePlace {
    pub handle: Handle,
    pub at: DVec2,
}

/// The corners of a rectangle centred on the origin, top-left first, clockwise (in the frame of
/// the outline, for a `w` by `h` rectangle).
fn corner(index: u8, w: f64, h: f64) -> DVec2 {
    let (x, y) = (w * 0.5, h * 0.5);
    match index {
        0 => DVec2::new(-x, -y),
        1 => DVec2::new(x, -y),
        2 => DVec2::new(x, y),
        _ => DVec2::new(-x, y),
    }
}

/// The direction into the rectangle from each corner.
fn inward(index: u8) -> DVec2 {
    match index {
        0 => DVec2::new(1.0, 1.0),
        1 => DVec2::new(-1.0, 1.0),
        2 => DVec2::new(-1.0, -1.0),
        _ => DVec2::new(1.0, -1.0),
    }
}

/// How far a corner's arc midpoint is from the corner, per unit of its radius, along the diagonal
/// (measured per axis): `1 - 1/sqrt(2)`.
const MIDPOINT: f64 = 1.0 - std::f64::consts::FRAC_1_SQRT_2;

/// The point of an oval on the ellipse of radii `rx` and `ry` at `deg` degrees (clockwise from
/// three o'clock), scaled by `k`.
fn on_oval(rx: f64, ry: f64, deg: f64, k: f64) -> DVec2 {
    let (s, c) = deg.to_radians().sin_cos();
    DVec2::new(rx * k * c, ry * k * s)
}

/// The middle of an oval's arc, in degrees: halfway from start to end.
fn middle(start: f64, end: f64) -> f64 {
    start + (end - start).rem_euclid(360.0) * 0.5
}

/// The handles of `primitive` placed by `placement` on the stage.
pub fn handles(primitive: &Primitive, placement: DAffine2) -> Vec<HandlePlace> {
    local_handles(primitive)
        .into_iter()
        .map(|(handle, at)| HandlePlace {
            handle,
            at: placement.transform_point2(at),
        })
        .collect()
}

/// The handles in the outline's own frame.
fn local_handles(primitive: &Primitive) -> Vec<(Handle, DVec2)> {
    match *primitive {
        Primitive::Rect { w, h, radii } => (0..4u8)
            .map(|i| {
                let r = radii[usize::from(i)];
                (
                    Handle::Corner(i),
                    corner(i, w, h) + inward(i) * (r * MIDPOINT),
                )
            })
            .collect(),
        Primitive::Oval {
            w,
            h,
            start,
            end,
            inner,
            ..
        } => {
            let (rx, ry) = (w * 0.5, h * 0.5);
            vec![
                (Handle::Start, on_oval(rx, ry, start, 1.0)),
                (Handle::End, on_oval(rx, ry, end, 1.0)),
                (Handle::Inner, on_oval(rx, ry, middle(start, end), inner)),
            ]
        }
    }
}

/// The commands that move `handle` of the primitive at `at` to the stage point `to`. A corner
/// takes the radius that puts its arc midpoint under the pointer; an angle takes the angle of the
/// pointer on the oval; the inner radius takes the share of the radius the pointer is at along the
/// arc's middle. Each is held to its range.
pub fn drag(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    handle: Handle,
    to: DVec2,
) -> Result<Vec<Command>, PrimitiveError> {
    let (primitive, placement) =
        primitive_at(document, scene, at).ok_or(PrimitiveError::NotPrimitive)?;
    let local = placement.inverse().transform_point2(to);
    let change = change_for(&primitive, handle, local)?;
    apply(document, scene, at, change)
}

/// The outline a drag of `handle` to `to` would make, on the stage, without changing anything: what
/// the stage draws while the handle is held. Its points are the ones [`drag`] would write.
pub fn preview(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    handle: Handle,
    to: DVec2,
) -> Result<Vec<PathSegment>, PrimitiveError> {
    let (primitive, placement) =
        primitive_at(document, scene, at).ok_or(PrimitiveError::NotPrimitive)?;
    let local = placement.inverse().transform_point2(to);
    let next = change_for(&primitive, handle, local)?.applied_to(primitive)?;
    let outline = next.outline().ok_or(PrimitiveError::NotFinite)?;
    flare_document::primitive::place(&outline, placement).ok_or(PrimitiveError::NotFinite)
}

/// The change a handle dragged to `local` (in the outline's frame) makes to `primitive`.
fn change_for(
    primitive: &Primitive,
    handle: Handle,
    local: DVec2,
) -> Result<Change, PrimitiveError> {
    match (*primitive, handle) {
        (Primitive::Rect { w, h, radii }, Handle::Corner(i)) => {
            let i = usize::from(i);
            let sign = inward(i as u8);
            let from = local - corner(i as u8, w, h);
            // The midpoint's distance from the corner, along both axes, is `r * MIDPOINT` each.
            let r = from.dot(sign) / (2.0 * MIDPOINT);
            let mut next = radii;
            next[i] = r;
            Ok(Change {
                radii: Some(next),
                ..Change::default()
            })
        }
        (Primitive::Oval { w, h, .. }, Handle::Start | Handle::End) => {
            let (rx, ry) = (w * 0.5, h * 0.5);
            if rx <= 0.0 || ry <= 0.0 {
                return Err(PrimitiveError::NoSize);
            }
            let deg = (local.y / ry)
                .atan2(local.x / rx)
                .to_degrees()
                .rem_euclid(360.0);
            Ok(match handle {
                Handle::Start => Change {
                    start: Some(deg),
                    ..Change::default()
                },
                _ => Change {
                    end: Some(deg),
                    ..Change::default()
                },
            })
        }
        (
            Primitive::Oval {
                w, h, start, end, ..
            },
            Handle::Inner,
        ) => {
            let (rx, ry) = (w * 0.5, h * 0.5);
            let u = on_oval(rx, ry, middle(start, end), 1.0);
            let t = if u.length_squared() > 0.0 {
                local.dot(u) / u.length_squared()
            } else {
                0.0
            };
            Ok(Change {
                inner: Some(t.clamp(0.0, flare_document::MAX_PRIMITIVE_INNER)),
                ..Change::default()
            })
        }
        _ => Err(PrimitiveError::WrongOption("this handle")),
    }
}
