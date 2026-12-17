//! The Free Transform frame turned with what it holds. A lone symbol instance that was rotated,
//! skewed or mirrored keeps a frame along its own sides, as in Animate, not the upright box around
//! it: its handles scale along the symbol's own width and height, and the frame turns with it.
//!
//! A [`Frame`] is a box in its own space (`local`) and the matrix that carries it onto the stage.
//! Everything a handle does is worked out in that space, where the frame is upright, and carried
//! back onto the stage, so the upright frame of any other selection is the same box with the
//! identity matrix.

use emath::{Pos2, Rect, Vec2};
use glamx::{DAffine2, DVec2};

use super::grab::Grab;
use super::handles::{self, CORNERS, Handle, ROTATE_KNOB, ROTATE_ZONE};

/// Below this, a matrix flattens the frame to a line and has no way back.
const SMALLEST_DETERMINANT: f64 = 1e-9;

/// The selection's frame: a box in its own space and the matrix that puts it on the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The box, in its own space.
    pub local: Rect,
    /// From that space onto the stage.
    pub to_stage: DAffine2,
}

fn dvec(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

fn pos(v: DVec2) -> Pos2 {
    Pos2::new(v.x as f32, v.y as f32)
}

impl Frame {
    /// The upright frame of `bounds`, on the stage as it is.
    pub fn upright(bounds: Rect) -> Self {
        Self {
            local: bounds,
            to_stage: DAffine2::IDENTITY,
        }
    }

    /// `local` put on the stage by `to_stage`. `None` when either is not finite, or the matrix
    /// flattens the box so a point on the stage cannot be taken back into it.
    pub fn new(local: Rect, to_stage: DAffine2) -> Option<Self> {
        let finite = local.min.is_finite()
            && local.max.is_finite()
            && to_stage.to_cols_array().iter().all(|v| v.is_finite());
        let solid = to_stage.matrix2.determinant().abs() > SMALLEST_DETERMINANT;
        (finite && solid).then_some(Self { local, to_stage })
    }

    /// Whether the frame is upright: turned by nothing, so it is the box around the selection.
    pub fn is_upright(&self) -> bool {
        self.to_stage == DAffine2::IDENTITY
    }

    /// Where the point `p` of the frame's own space is on the stage.
    pub fn stage(&self, p: Pos2) -> Pos2 {
        pos(self.to_stage.transform_point2(dvec(p)))
    }

    /// Where the stage point `p` is in the frame's own space.
    pub fn local_point(&self, p: Pos2) -> Pos2 {
        pos(self.to_stage.inverse().transform_point2(dvec(p)))
    }

    /// Where `handle` sits on the stage.
    pub fn handle(&self, handle: Handle) -> Pos2 {
        self.stage(handle.position(self.local))
    }

    /// The corners on the stage, clockwise from the top left of the frame's own space.
    pub fn corners(&self) -> [Pos2; 4] {
        [
            self.handle(Handle::TopLeft),
            self.handle(Handle::TopRight),
            self.handle(Handle::BottomRight),
            self.handle(Handle::BottomLeft),
        ]
    }

    /// The middle of the frame, on the stage.
    pub fn center(&self) -> Pos2 {
        self.stage(self.local.center())
    }

    /// The upright box around the frame on the stage.
    pub fn bounds(&self) -> Rect {
        let [a, b, c, d] = self.corners();
        Rect::from_points(&[a, b, c, d])
    }

    /// The frame carried along by `m`, a change made on the stage: a move shows it moved, and
    /// a scale or skew made along the frame's own sides keeps it along them.
    #[must_use]
    pub fn moved_by(&self, m: DAffine2) -> Self {
        Self::new(self.local, m * self.to_stage).unwrap_or(*self)
    }

    /// The direction out from the middle through `corner`'s side of the frame, on the stage.
    fn outward(&self, corner: Handle) -> Option<Vec2> {
        let (dx, dy) = corner.direction();
        if dx == 0 || dy == 0 {
            return None;
        }
        // A mirrored frame still puts its knobs outside.
        let flip = |sign: f32| if sign < 0.0 { -1.0 } else { 1.0 };
        let wide = flip(self.local.width()) * f32::from(dx);
        let tall = flip(self.local.height()) * f32::from(dy);
        let out = self
            .to_stage
            .matrix2
            .mul_vec2(DVec2::new(f64::from(wide), f64::from(tall)));
        let out = Vec2::new(out.x as f32, out.y as f32);
        (out.length() > 1e-6).then(|| out.normalized())
    }

    /// Where the rotate knob of `corner` sits, `radius` being the handles' pick radius: out from
    /// the corner along the frame's diagonal, as [`handles::rotate_knob`] puts it on an upright
    /// frame. `None` for an edge handle.
    pub fn rotate_knob(&self, corner: Handle, radius: f32) -> Option<Pos2> {
        Some(self.handle(corner) + self.outward(corner)? * radius * ROTATE_KNOB)
    }

    /// Whether `point` is inside the frame.
    pub fn contains(&self, point: Pos2) -> bool {
        point.is_finite() && self.local.contains(self.local_point(point))
    }

    /// The handle within `radius` of `point` on the stage, nearest first.
    pub fn pick(&self, point: Pos2, radius: f32) -> Option<Handle> {
        if !point.is_finite() {
            return None;
        }
        Handle::ALL
            .into_iter()
            .map(|h| (h, (self.handle(h) - point).length()))
            .filter(|(_, d)| d.is_finite() && *d <= radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, _)| h)
    }

    /// Whether `point` turns the selection: on a rotate knob, or just outside a corner beyond
    /// the scale handle's reach, as [`handles::in_rotate_zone`] has it on an upright frame.
    pub fn in_rotate_zone(&self, point: Pos2, radius: f32) -> bool {
        if !point.is_finite() || radius <= 0.0 || self.contains(point) {
            return false;
        }
        CORNERS.into_iter().any(|corner| {
            let distance = (self.handle(corner) - point).length();
            let on_knob = self
                .rotate_knob(corner, radius)
                .is_some_and(|knob| (knob - point).length() <= radius);
            on_knob || (distance > radius && distance <= radius * ROTATE_ZONE)
        })
    }

    /// What a press at `point` takes hold of, as [`super::grab_at`] says for an upright frame.
    pub fn grab_at(&self, point: Pos2, radius: f32, skew: bool) -> Option<Grab> {
        if let Some(handle) = self.pick(point, radius) {
            return Some(if skew && handle.is_edge() {
                Grab::Skew(handle)
            } else {
                Grab::Scale(handle)
            });
        }
        if self.in_rotate_zone(point, radius) {
            return Some(Grab::Rotate);
        }
        self.contains(point).then_some(Grab::Move)
    }

    /// `m`, a change in the frame's own space, as a change on the stage.
    fn on_stage(&self, m: DAffine2) -> DAffine2 {
        self.to_stage * m * self.to_stage.inverse()
    }

    /// The change on the stage that drags `handle` to `pointer`, scaling along the frame's own
    /// sides about the opposite handle. `None` when it changes nothing.
    pub fn scale_matrix(&self, handle: Handle, pointer: Pos2, uniform: bool) -> Option<DAffine2> {
        let at = self.local_point(pointer);
        let scale = handles::scale_for(self.local, handle, at, uniform)?;
        (scale != (1.0, 1.0)).then(|| self.on_stage(handles::matrix(self.local, handle, scale)))
    }

    /// The change on the stage that slides the edge of `handle` along itself to `pointer`, the
    /// opposite edge staying put. `None` for a corner, or when it changes nothing.
    pub fn skew_matrix(&self, handle: Handle, pointer: Pos2) -> Option<DAffine2> {
        let at = self.local_point(pointer);
        let k = handles::skew_for(self.local, handle, at)?;
        (k != 0.0).then(|| self.on_stage(handles::skew_matrix(self.local, handle, k)))
    }
}
