//! Asset Warp's deformation: a rigid moving-least-squares warp (Schaefer, McPhee and Warren,
//! 2006) that carries each point to where the pins took its neighbourhood. A point near a pin
//! moves with it, a point far from every pin stays nearly where it was, and a point between pins
//! turns as they turn but does not stretch. The warp is the pure function the document, the
//! renderer and the tools will share; the pins, their commands and their drawing are not here yet
//! (see `docs/decisions/ASSET-WARP.md`).

use glamx::DVec2;

/// The most pins a warp may hold.
pub const MAX_PINS: usize = 64;
/// The most points one warp call takes; a path is flattened within this bound.
pub const MAX_POINTS: usize = 20_000;

/// A pin: where it was placed (`rest`) and where it is now (`at`), in the element's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub rest: DVec2,
    pub at: DVec2,
}

/// Why a warp is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WarpError {
    #[error("a warp holds at most {MAX_PINS} pins, not {0}")]
    TooManyPins(usize),
    #[error("a warp needs finite pin positions")]
    NotFinite,
    #[error("a warp takes at most {MAX_POINTS} points, not {0}")]
    TooManyPoints(usize),
}

/// Warps `points` by `pins`. With no pins the points stay; a pin that sits exactly on a point
/// moves that point to its `at` exactly. Refuses more than [`MAX_PINS`] pins, a non-finite pin or
/// point, and more than [`MAX_POINTS`] points.
pub fn warp_points(pins: &[Pin], points: &[DVec2]) -> Result<Vec<DVec2>, WarpError> {
    if pins.len() > MAX_PINS {
        return Err(WarpError::TooManyPins(pins.len()));
    }
    if points.len() > MAX_POINTS {
        return Err(WarpError::TooManyPoints(points.len()));
    }
    let finite = |p: &DVec2| p.is_finite();
    if !pins.iter().all(|pin| finite(&pin.rest) && finite(&pin.at)) || !points.iter().all(finite) {
        return Err(WarpError::NotFinite);
    }
    Ok(points.iter().map(|&v| warp_point(pins, v)).collect())
}

/// Where the rigid warp carries `v`: a rotation and translation fitted to the pins, weighted by
/// the inverse square of their distance from `v`.
pub fn warp_point(pins: &[Pin], v: DVec2) -> DVec2 {
    if pins.is_empty() {
        return v;
    }
    if let Some(pin) = pins.iter().find(|pin| pin.rest == v) {
        return pin.at;
    }
    let (mut weight, mut rest_sum, mut at_sum) = (0.0, DVec2::ZERO, DVec2::ZERO);
    for pin in pins {
        let w = 1.0 / (pin.rest - v).length_squared();
        weight += w;
        rest_sum += pin.rest * w;
        at_sum += pin.at * w;
    }
    let (rest_centre, at_centre) = (rest_sum / weight, at_sum / weight);
    // The best rotation, by the 2D Procrustes fit of the centred pins: the sums of their dot and
    // cross products give its cosine and sine.
    let (mut dot, mut cross) = (0.0, 0.0);
    for pin in pins {
        let p = pin.rest - rest_centre;
        let q = pin.at - at_centre;
        let w = 1.0 / (pin.rest - v).length_squared();
        dot += w * p.dot(q);
        cross += w * (p.x * q.y - p.y * q.x);
    }
    let norm = dot.hypot(cross);
    let (cos, sin) = if norm > 0.0 {
        (dot / norm, cross / norm)
    } else {
        (1.0, 0.0)
    };
    let d = v - rest_centre;
    let rotated = DVec2::new(cos * d.x - sin * d.y, sin * d.x + cos * d.y);
    at_centre + rotated
}
