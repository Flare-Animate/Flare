//! The rigid moving-least-squares warp (Schaefer, McPhee and Warren, 2006): a point is carried by
//! the rotation and translation that best fit the pins, each pin weighted by the inverse square of
//! its distance from the point. A point near a pin moves with it, a point far from every pin stays
//! nearly where it was, and a point between pins turns as they turn without stretching.

use glamx::DVec2;

use super::WarpPin;

/// Where the warp carries every point in `points`. With no pins the points stay; a point that sits
/// exactly on a pin's rest moves to that pin's `at` exactly.
pub fn warp_points(pins: &[WarpPin], points: &[DVec2]) -> Vec<DVec2> {
    points.iter().map(|&v| warp_point(pins, v)).collect()
}

/// Where the warp carries `v`.
pub fn warp_point(pins: &[WarpPin], v: DVec2) -> DVec2 {
    if pins.is_empty() {
        return v;
    }
    if let Some(pin) = pins.iter().find(|pin| pin.rest().as_vec() == v) {
        return pin.at().as_vec();
    }
    let (mut weight, mut rest_sum, mut at_sum) = (0.0, DVec2::ZERO, DVec2::ZERO);
    for pin in pins {
        let w = 1.0 / (pin.rest().as_vec() - v).length_squared();
        weight += w;
        rest_sum += pin.rest().as_vec() * w;
        at_sum += pin.at().as_vec() * w;
    }
    let (rest_centre, at_centre) = (rest_sum / weight, at_sum / weight);
    // The best rotation is the 2D Procrustes fit of the centred pins: the weighted sums of their
    // dot and cross products give its cosine and sine.
    let (mut dot, mut cross) = (0.0, 0.0);
    for pin in pins {
        let p = pin.rest().as_vec() - rest_centre;
        let q = pin.at().as_vec() - at_centre;
        let w = 1.0 / (pin.rest().as_vec() - v).length_squared();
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
