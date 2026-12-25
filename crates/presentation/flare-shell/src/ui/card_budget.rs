//! What the window sends to the graphics card each frame is kept within what the card takes. A
//! frame whose shapes come to more (thousands upon thousands of them) would make the card refuse
//! it, and wgpu would close the program; such a frame is drawn without the shapes past the limit
//! instead, which the next, lighter frame puts right.

use egui::ClippedPrimitive;
use egui::epaint::{Primitive, Vertex};

/// `primitives` cut off at the first mesh that would take the frame's indices or vertices past
/// `max_bytes` each, and whether any were left out. egui's renderer doubles a buffer that has to
/// grow, so the frame is held to half of what one buffer may be.
pub(super) fn within_card(
    primitives: Vec<ClippedPrimitive>,
    max_bytes: u64,
) -> (Vec<ClippedPrimitive>, bool) {
    let budget = max_bytes / 2;
    let (mut indices, mut vertices) = (0u64, 0u64);
    let mut kept = Vec::with_capacity(primitives.len());
    let total = primitives.len();
    for primitive in primitives {
        if let Primitive::Mesh(mesh) = &primitive.primitive {
            let more_indices = indices + 4 * mesh.indices.len() as u64;
            let more_vertices = vertices + size_of::<Vertex>() as u64 * mesh.vertices.len() as u64;
            if more_indices > budget || more_vertices > budget {
                break;
            }
            (indices, vertices) = (more_indices, more_vertices);
        }
        kept.push(primitive);
    }
    let cut = kept.len() < total;
    (kept, cut)
}

#[cfg(test)]
#[path = "card_budget_tests.rs"]
mod tests;
