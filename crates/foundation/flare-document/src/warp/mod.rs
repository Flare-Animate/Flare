//! Asset Warp: pins set on a shape or a bitmap, and where each has been dragged. The element's
//! own points are never changed; the warp is applied to them when the element is drawn, so an
//! edit, an undo or a tween always starts from the artwork as it was drawn.
//!
//! A pin keeps two points: `rest`, where it was placed, which never changes, and `at`, where it is
//! now. A keyframe stores `at`, so a tween between two keyframes moves the pins between them. The
//! deformation itself (the rigid moving-least-squares warp) and path flattening are in
//! [`deform`] and [`path`]; the commands that place and drag pins are in `flare_tools::warp`.

mod deform;
mod mesh;
mod path;
#[cfg(test)]
mod tests;

pub use deform::{warp_point, warp_points};
pub use mesh::{MeshCell, mesh};
pub use path::{Polyline, flatten, warp_path};

use flare_core::DocumentPoint;
use glamx::DAffine2;
use thiserror::Error;

/// The most pins one warp holds.
pub const MAX_WARP_PINS: usize = 64;
/// The fewest and most cells a bitmap's mesh has along its longer side.
pub const MIN_WARP_GRID: u8 = 4;
pub const MAX_WARP_GRID: u8 = 48;
/// The mesh a new warp starts with.
pub const DEFAULT_WARP_GRID: u8 = 16;
/// The most points a shape's flattened outline may take when it is warped; a shape with more is
/// drawn unwarped rather than slowly.
pub const MAX_WARP_POINTS: usize = 20_000;

/// Why a warp edit is refused. The warp it was asked of is left as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WarpError {
    #[error("a warp holds at most {MAX_WARP_PINS} pins, not {0}")]
    TooManyPins(usize),
    #[error(
        "a warp's mesh is {MIN_WARP_GRID} to {MAX_WARP_GRID} cells along its longer side, not {0}"
    )]
    BadGrid(u8),
    #[error("there is no pin {0} to change")]
    NoSuchPin(usize),
    #[error("a warp's outline has more than {MAX_WARP_POINTS} points, not {0}")]
    TooManyPoints(usize),
}

/// A pin: where it was placed (`rest`) and where it is now (`at`), in the element's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpPin {
    rest: DocumentPoint,
    at: DocumentPoint,
}

impl WarpPin {
    /// A pin placed where it stands: its `at` is its `rest`.
    pub fn placed(rest: DocumentPoint) -> Self {
        Self { rest, at: rest }
    }

    /// The same pin, where it is now; its rest stays.
    #[must_use]
    pub fn moved_to(self, at: DocumentPoint) -> Self {
        Self { at, ..self }
    }

    pub fn rest(&self) -> DocumentPoint {
        self.rest
    }

    pub fn at(&self) -> DocumentPoint {
        self.at
    }
}

/// The pins of one element and the mesh of a bitmap warp.
#[derive(Debug, Clone, PartialEq)]
pub struct Warp {
    pins: Vec<WarpPin>,
    grid: u8,
}

impl Warp {
    /// A warp with these pins and mesh. Refused past [`MAX_WARP_PINS`] pins or outside the mesh's
    /// range.
    pub fn new(pins: Vec<WarpPin>, grid: u8) -> Result<Self, WarpError> {
        if pins.len() > MAX_WARP_PINS {
            return Err(WarpError::TooManyPins(pins.len()));
        }
        if !(MIN_WARP_GRID..=MAX_WARP_GRID).contains(&grid) {
            return Err(WarpError::BadGrid(grid));
        }
        Ok(Self { pins, grid })
    }

    /// A warp with no pins and the default mesh.
    pub fn empty() -> Self {
        Self {
            pins: Vec::new(),
            grid: DEFAULT_WARP_GRID,
        }
    }

    pub fn pins(&self) -> &[WarpPin] {
        &self.pins
    }

    pub fn grid(&self) -> u8 {
        self.grid
    }

    /// Whether no pin is set, so the element is drawn as it was.
    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }

    /// This warp with one more pin, placed where it stands. Refused past the pin limit.
    pub fn with_pin_added(&self, rest: DocumentPoint) -> Result<Self, WarpError> {
        let mut pins = self.pins.clone();
        pins.push(WarpPin::placed(rest));
        Self::new(pins, self.grid)
    }

    /// This warp with pin `index` moved to `to`. Refused when there is no such pin.
    pub fn with_pin_moved(&self, index: usize, to: DocumentPoint) -> Result<Self, WarpError> {
        let mut pins = self.pins.clone();
        let pin = pins.get_mut(index).ok_or(WarpError::NoSuchPin(index))?;
        *pin = pin.moved_to(to);
        Self::new(pins, self.grid)
    }

    /// This warp without pin `index`. Refused when there is no such pin.
    pub fn with_pin_removed(&self, index: usize) -> Result<Self, WarpError> {
        if index >= self.pins.len() {
            return Err(WarpError::NoSuchPin(index));
        }
        let mut pins = self.pins.clone();
        pins.remove(index);
        Self::new(pins, self.grid)
    }

    /// This warp with its mesh set to `grid` cells along the longer side.
    pub fn with_grid(&self, grid: u8) -> Result<Self, WarpError> {
        Self::new(self.pins.clone(), grid)
    }

    /// The warp `t` of the way from `a` to `b` (0 is `a`, 1 is `b`). Pins are matched by index:
    /// when both warps have the same pins, each pin's `at` moves between its two places, while
    /// the rests and the mesh stay those of `a`. Warps that do not match hold the nearer one.
    pub fn tween(a: &Warp, b: &Warp, t: f64) -> Warp {
        let t = t.clamp(0.0, 1.0);
        if a.pins.len() != b.pins.len() || (a.is_empty() && b.is_empty()) {
            return if t < 0.5 { a.clone() } else { b.clone() };
        }
        let pins = a
            .pins
            .iter()
            .zip(&b.pins)
            .map(|(x, y)| {
                let at = x.at.as_vec().lerp(y.at.as_vec(), t);
                DocumentPoint::new(at.x, at.y)
                    .map(|at| x.moved_to(at))
                    .unwrap_or(*x)
            })
            .collect();
        Warp { pins, grid: a.grid }
    }

    /// This warp with every rest and `at` mapped through `matrix`, so it follows an element that
    /// is moved, turned or scaled as its outline is.
    pub fn mapped(&self, matrix: DAffine2) -> Warp {
        let map = |p: DocumentPoint| {
            let q = matrix.transform_point2(p.as_vec());
            DocumentPoint::new(q.x, q.y).unwrap_or(p)
        };
        Warp {
            pins: self
                .pins
                .iter()
                .map(|pin| WarpPin {
                    rest: map(pin.rest),
                    at: map(pin.at),
                })
                .collect(),
            grid: self.grid,
        }
    }
}
