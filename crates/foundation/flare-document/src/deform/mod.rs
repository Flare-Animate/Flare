//! Deformers: a grid or a bend line that bends vector artwork and keeps it vector, for squash and
//! stretch, a rubber hose arm, or any warp that a matrix cannot make.
//!
//! A deformer is kept in the space it works in, a symbol's own (on an instance) or the layer's (on
//! a keyframe), as a rest pose and a posed one: where its points were when it was put on, and
//! where they are now. Artwork at a rest point moves to the posed point, and everything between
//! follows smoothly. Paths are bent piece by piece into new Bézier curves (see `path`), so a
//! deformed drawing is still a drawing: it scales without blurring and its lines keep their width.
//!
//! A keyframe's deformer tweens to the next keyframe's point by point, as its matrix does.

mod bend;
mod grid;
mod path;
mod presets;
mod vertex;

#[cfg(test)]
mod smooth_tests;
#[cfg(test)]
mod tests;

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glamx::DVec2;
use thiserror::Error;

pub use bend::Bend;
pub use grid::{Grid, GridHandles};
pub use path::{MAX_PIECES, deform_shape};
pub use presets::{BendPreset, GridPreset};
pub use vertex::{BendVertex, VertexKind};

/// Fewest and most columns or rows a grid can have.
pub const MIN_GRID: usize = 2;
pub const MAX_GRID: usize = 16;

/// Fewest and most points a bend line can have.
pub const MIN_BEND_POINTS: usize = 2;
pub const MAX_BEND_POINTS: usize = 32;

/// Larger than any drawing: a deformer's points stay within it, so nothing it does overflows.
pub const MAX_COORDINATE: f64 = 1.0e7;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DeformerError {
    #[error("a deformer grid has {MIN_GRID} to {MAX_GRID} columns and rows")]
    GridSize,
    #[error("a deformer's rest area must be wider and taller than nothing")]
    EmptyArea,
    #[error("a bend line has {MIN_BEND_POINTS} to {MAX_BEND_POINTS} points")]
    BendSize,
    #[error("a bend line's points must not repeat one after another")]
    RepeatedPoint,
    #[error("a deformer needs {expected} points, not {got}")]
    PointCount { expected: usize, got: usize },
    #[error("deformer points must be finite and within {MAX_COORDINATE}")]
    OutOfRange,
    #[error("no point {0} in this deformer")]
    NoSuchPoint(usize),
}

/// What bends a keyframe's or an instance's artwork.
#[derive(Debug, Clone, PartialEq)]
pub enum Deformer {
    /// A grid over the artwork: squash, stretch, bulge, warp.
    Grid(Grid),
    /// A line through the artwork that it follows: a rubber hose arm, a tail, a bending stalk.
    Bend(Bend),
}

impl Deformer {
    /// The same deformer with its points back where they rest: it changes nothing.
    #[must_use]
    pub fn rest(&self) -> Self {
        match self {
            Self::Grid(grid) => Self::Grid(grid.rest()),
            Self::Bend(bend) => Self::Bend(bend.rest_pose()),
        }
    }

    /// Whether every point is where it rests, so the deformer changes nothing.
    pub fn is_rest(&self) -> bool {
        match self {
            Self::Grid(grid) => grid.is_rest(),
            Self::Bend(bend) => bend.is_rest(),
        }
    }

    /// The posed points, in order: a grid's row by row from the top left, a bend line's from
    /// its start.
    pub fn points(&self) -> &[DVec2] {
        match self {
            Self::Grid(grid) => grid.points(),
            Self::Bend(bend) => bend.points(),
        }
    }

    /// Where each point rests, in the same order as [`Self::points`].
    pub fn rest_points(&self) -> Vec<DVec2> {
        match self {
            Self::Grid(grid) => grid.rest_points(),
            Self::Bend(bend) => bend.rest().to_vec(),
        }
    }

    /// The same deformer with point `index` moved to `to`.
    ///
    /// # Errors
    /// No such point, or a position out of range.
    pub fn moved(&self, index: usize, to: DVec2) -> Result<Self, DeformerError> {
        let mut points = self.points().to_vec();
        *points
            .get_mut(index)
            .ok_or(DeformerError::NoSuchPoint(index))? = to;
        self.with_points(points)
    }

    /// The same deformer posed with `points`, in the order of [`Self::points`].
    ///
    /// # Errors
    /// The wrong number of points, or a position out of range.
    pub fn with_points(&self, points: Vec<DVec2>) -> Result<Self, DeformerError> {
        Ok(match self {
            Self::Grid(grid) => Self::Grid(grid.clone().with_points(points)?),
            Self::Bend(bend) => Self::Bend(bend.clone().with_points(points)?),
        })
    }

    /// Whether this and `other` can tween point by point: the same kind, the same number of
    /// points, the same rest pose.
    pub fn tweens_with(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Grid(a), Self::Grid(b)) => a.same_rest(b),
            (Self::Bend(a), Self::Bend(b)) => a.rest() == b.rest(),
            _ => false,
        }
    }

    /// The pose `t` of the way (0 to 1, eased by the caller) toward `other`'s. A deformer it
    /// cannot tween with holds this one.
    #[must_use]
    pub fn between(&self, other: &Self, t: f64) -> Self {
        if !self.tweens_with(other) || !t.is_finite() {
            return self.clone();
        }
        let points = self
            .points()
            .iter()
            .zip(other.points())
            .map(|(a, b)| a.lerp(*b, t))
            .collect();
        let posed = self.with_points(points).unwrap_or_else(|_| self.clone());
        // A bend line's handles go between the two poses too.
        match (posed, other) {
            (Self::Bend(bend), Self::Bend(to)) => {
                // Start and end from the handles each curve shows, so a point gaining or losing
                // handles turns smoothly into its new shape.
                let from = match self {
                    Self::Bend(start) => start.shown_vertices(),
                    Self::Grid(_) => bend.shown_vertices(),
                };
                let vertices = from
                    .into_iter()
                    .zip(to.shown_vertices())
                    .map(|(a, b)| a.between(b, t))
                    .collect();
                Self::Bend(bend.clone().with_vertices(vertices).unwrap_or(bend))
            }
            // A grid's handles go between the two poses too, from those each shows, when
            // either pose has handles of its own.
            (Self::Grid(grid), Self::Grid(to)) => {
                let from = match self {
                    Self::Grid(start) => start.clone(),
                    Self::Bend(_) => grid.clone(),
                };
                let own = from.handles().iter().any(Option::is_some)
                    || to.handles().iter().any(Option::is_some);
                if !own {
                    return Self::Grid(grid);
                }
                let handles = from
                    .shown_handles()
                    .into_iter()
                    .zip(to.shown_handles())
                    .map(|(a, b)| Some(a.between(b, t)))
                    .collect();
                Self::Grid(grid.clone().with_handles(handles).unwrap_or(grid))
            }
            (posed, _) => posed,
        }
    }

    /// Where the deformer takes `p`, a point of the space it works in.
    pub fn map(&self, p: DVec2) -> DVec2 {
        self.mapper().map(p)
    }

    /// The deformer made ready to move many points: what each point needs is worked out once.
    pub fn mapper(&self) -> Mapper {
        match self {
            Self::Grid(grid) => Mapper::Grid(grid.clone()),
            Self::Bend(bend) => Mapper::Bend(bend::Prepared::new(bend)),
        }
    }

    /// A hash of the pose: two deformers with one fingerprint bend artwork the same way.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        matches!(self, Self::Bend(_)).hash(&mut hasher);
        for p in self.points().iter().chain(&self.rest_points()) {
            p.x.to_bits().hash(&mut hasher);
            p.y.to_bits().hash(&mut hasher);
        }
        match self {
            Self::Grid(grid) => {
                grid.columns().hash(&mut hasher);
                for handles in grid.handles() {
                    let Some(h) = handles else {
                        0u8.hash(&mut hasher);
                        continue;
                    };
                    for v in [h.left, h.right, h.up, h.down] {
                        v.x.to_bits().hash(&mut hasher);
                        v.y.to_bits().hash(&mut hasher);
                    }
                }
            }
            Self::Bend(bend) => {
                for v in bend.vertices() {
                    v.kind.hash(&mut hasher);
                    for h in [v.handle_in, v.handle_out] {
                        h.x.to_bits().hash(&mut hasher);
                        h.y.to_bits().hash(&mut hasher);
                    }
                }
            }
        }
        hasher.finish()
    }
}

/// A deformer ready to move points (see [`Deformer::mapper`]).
#[derive(Debug, Clone)]
pub enum Mapper {
    Grid(Grid),
    Bend(bend::Prepared),
}

impl Mapper {
    /// Where the deformer takes `p`.
    pub fn map(&self, p: DVec2) -> DVec2 {
        let mapped = match self {
            Self::Grid(grid) => grid.map(p),
            Self::Bend(bend) => bend.map(p),
        };
        if mapped.is_finite() { mapped } else { p }
    }

    /// Where a curve's handle from `from` toward `handle` goes once `from` is at `mapped`: along
    /// the direction the deformer turns that way there, so bent curves join as smoothly as they
    /// did, instead of the handle's tip being moved as if it lay on the artwork.
    pub fn handle(&self, from: DVec2, handle: DVec2, mapped: DVec2) -> DVec2 {
        const STEP: f64 = 1e-3;
        let reach = handle - from;
        if reach.length_squared() < 1e-24 {
            return mapped;
        }
        let ahead = self.map(from + reach * STEP);
        let moved = mapped + (ahead - mapped) / STEP;
        if moved.is_finite() { moved } else { mapped }
    }
}

fn checked(points: Vec<DVec2>) -> Result<Arc<[DVec2]>, DeformerError> {
    if points
        .iter()
        .all(|p| p.is_finite() && p.abs().max_element() <= MAX_COORDINATE)
    {
        Ok(points.into())
    } else {
        Err(DeformerError::OutOfRange)
    }
}

/// A Catmull-Rom spline's point `t` (0 to 1) of the way from `p1` to `p2`, `p0` and `p3` on
/// either side: it passes through every point it is given, so a point dragged on the stage takes
/// the artwork under it exactly there, and it keeps straight lines straight.
fn catmull_rom(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2, t: f64) -> DVec2 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((-t3 + 2.0 * t2 - t) * p0
        + (3.0 * t3 - 5.0 * t2 + 2.0) * p1
        + (-3.0 * t3 + 4.0 * t2 + t) * p2
        + (t3 - t2) * p3)
}
