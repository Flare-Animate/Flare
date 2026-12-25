//! The order a scene's layers are drawn in when some of them have a depth (Animate's Layer
//! Depth): the deepest first, and ties in the timeline's order, so a layer at depth 0 keeps the
//! stacking it has when no layer has depth. The stage while editing, every export and the
//! publishers all use this order (`decisions/LAYER-DEPTH.md`).

use flare_document::Layer;

/// Indices of `layers` in the order they are drawn: bottom first, then by depth, deepest first.
pub fn draw_order(layers: &[Layer], frame: u32) -> Vec<usize> {
    // Layers are ordered top to bottom, so drawing bottom first is reverse order.
    let mut order: Vec<usize> = (0..layers.len()).rev().collect();
    if layers.iter().any(Layer::has_depth) {
        order.sort_by(|&a, &b| {
            layers[b]
                .depth_at(frame)
                .total_cmp(&layers[a].depth_at(frame))
        });
    }
    order
}
