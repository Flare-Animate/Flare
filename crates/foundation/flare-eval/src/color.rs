//! An instance's color effect on what it draws. Each shape is recolored on its own, as Flash
//! does, so a faded symbol's overlapping parts show through each other as they would there.

use flare_document::{ColorTransform, Gradient, Shape};

/// `shape` with its fill, gradient and stroke changed by `color`; its identity is kept so it
/// can still be picked on the stage.
pub(crate) fn recolored(shape: &Shape, color: &ColorTransform) -> Shape {
    let gradient = shape.gradient();
    let mut out = shape.clone().with_fill(color.apply(shape.fill()));
    if let Some(gradient) = gradient
        && let Ok(changed) = Gradient::linear(
            gradient.from(),
            gradient.to(),
            color.apply(gradient.start()),
            color.apply(gradient.end()),
        )
    {
        out = out.with_gradient(changed);
    }
    if let Some(stroke) = shape.stroke() {
        out = out.restroked(Some(stroke.with_color(color.apply(stroke.color()))));
    }
    out
}

/// The phase of a drawn shape that is a tween step `phase` seen through `color`: a recolored
/// shape is another picture from the shape itself, so caches keyed on identity and phase keep
/// them apart. Never 0 for a changed color, which is the document's own shape.
pub(crate) fn phase_with(phase: u64, color: &ColorTransform) -> u64 {
    if color.is_identity() {
        phase
    } else {
        (phase ^ color.fingerprint().rotate_left(17)).max(1)
    }
}
