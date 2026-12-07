//! The Rectangle and Oval tools with Shift held: the box dragged out keeps equal sides, so they
//! draw a square or a circle.

use emath::{Pos2, Vec2};

#[cfg(test)]
mod tests;

/// Where a box dragged from `from` ends when the pointer is at `to` and its sides are held equal:
/// both sides take the longer of the two, each still going the way the pointer went, so the
/// square grows toward the pointer from the corner the drag began at. A point that is not finite
/// gives `to` back unchanged.
pub fn square(from: Pos2, to: Pos2) -> Pos2 {
    if !from.is_finite() || !to.is_finite() {
        return to;
    }
    let drag = to - from;
    let side = drag.x.abs().max(drag.y.abs());
    // A side the pointer has not moved along goes right or down, as a plain drag would.
    let way = |d: f32| if d < 0.0 { -1.0 } else { 1.0 };
    from + Vec2::new(way(drag.x), way(drag.y)) * side
}
