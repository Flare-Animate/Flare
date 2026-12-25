//! An instance's color effect on what it draws. Each shape is recolored on its own, as Flash
//! does, so a faded symbol's overlapping parts show through each other as they would there.

use flare_document::{ColorTransform, Gradient, GradientStop, Shape};

/// `shape` with its fill, gradient and stroke changed by `color`; its identity is kept so it
/// can still be picked on the stage. A picture fill is kept as it is.
pub(crate) fn recolored(shape: &Shape, color: &ColorTransform) -> Shape {
    let mut out = shape.clone().with_fallback_fill(color.apply(shape.fill()));
    if let Some(gradient) = shape.gradient()
        && let Some(changed) = recolored_gradient(&gradient, color)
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

/// `gradient` with every stop's colour changed by `color`, its kind, spread and places kept.
fn recolored_gradient(gradient: &Gradient, color: &ColorTransform) -> Option<Gradient> {
    let stops: Vec<GradientStop> = gradient
        .stops()
        .iter()
        .map(|stop| GradientStop::new(stop.offset(), color.apply(stop.color())))
        .collect::<Result<_, _>>()
        .ok()?;
    Gradient::new(
        gradient.kind(),
        gradient.from(),
        gradient.to(),
        gradient.spread(),
        &stops,
    )
    .ok()
}
