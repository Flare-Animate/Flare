//! Tweens between a span and the next: the in-between shape of a shape tween, the in-between
//! matrix and color of a motion tween.

use std::borrow::Cow;

use flare_document::{
    ColorEffect, ColorTransform, Content, Instance, Layer, Shape, Tween, TweenProperty,
};
use glamx::DAffine2;

use crate::{EvalError, affine, guide, morph};

/// The shape a span shows at `frame`: its own, or a step of its shape tween toward the next
/// adjacent span's shape. A tween that cannot be built (no shape after it, or two outlines that
/// cannot be matched) holds the span's own shape.
pub(crate) fn shape_at<'a>(
    layer: &'a Layer,
    span: &'a flare_document::FrameSpan,
    frame: u32,
    shape: &'a Shape,
) -> (Cow<'a, Shape>, u64) {
    let own = (Cow::Borrowed(shape), 0);
    if span.tween() != Tween::Shape || frame == span.start() {
        return own;
    }
    let Some(Content::Shape(target)) = layer.span_at_start(span.end()).map(|next| next.content())
    else {
        return own;
    };
    let t = morph::span_fraction(
        span,
        f64::from(frame - span.start()) / f64::from(span.duration().get()),
    );
    match morph::morph_hinted(shape, target, span.hints(), t) {
        // Not zero, so a step is never taken for the shape itself.
        Some(step) => (Cow::Owned(step), t.to_bits().max(1)),
        None => own,
    }
}

/// How far along each part of a classic tween is at `raw` (0 to 1) of its time: by the part's
/// own ease when the parts ease separately, else all by the keyframe's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Progress {
    pub matrix: affine::Fractions,
    pub color: f64,
}

impl Progress {
    fn of(span: &flare_document::FrameSpan, raw: f64) -> Self {
        let main = morph::span_fraction(span, raw);
        let eases = span.property_eases();
        let part = |p: TweenProperty| {
            eases
                .and_then(|e| e.get(p))
                .map_or(main, |ease| ease.fraction(raw))
        };
        Self {
            matrix: affine::Fractions {
                position: part(TweenProperty::Position),
                rotation: part(TweenProperty::Rotation),
                scale: part(TweenProperty::Scale),
            },
            color: part(TweenProperty::Color),
        }
    }
}

/// Where a motion tween on `instance` is going at `frame`: the instance it ends at and how far
/// along (eased) each part is. `None` when the span does not tween or nothing it can tween to is
/// next: the keyframe then holds.
fn motion_target<'l>(
    layer: &'l Layer,
    frame: u32,
    instance: &Instance,
) -> Option<(&'l Instance, Progress)> {
    let span = layer.span_at(frame)?;
    if span.tween() != Tween::Linear {
        return None;
    }
    let Content::Instance(target) = layer.span_at_start(span.end())?.content() else {
        return None;
    };
    if target.symbol() != instance.symbol() {
        return None;
    }
    let raw = f64::from(frame - span.start()) / f64::from(span.duration().get());
    Some((target, Progress::of(span, raw)))
}

/// Applies a linear motion tween toward the next adjacent span on the same layer.
///
/// Interpolates rotation (shortest arc), signed scales, skew and translation, so shear and
/// reflection tween like any other matrix; only a non-finite matrix is an error.
pub(crate) fn tweened(
    layer: &Layer,
    frame: u32,
    instance: &Instance,
    guide: Option<&Shape>,
) -> Result<DAffine2, EvalError> {
    let (id, from) = (instance.id(), instance.transform().as_affine());
    let Some((target, t)) = motion_target(layer, frame, instance) else {
        return Ok(from);
    };
    let to = target.transform().as_affine();
    // With a guide the registration point rides the guide's path, from its start to its end,
    // instead of going straight from one position to the other.
    let position = guide.and_then(|shape| guide::point_along(shape.path(), t.matrix.position));
    affine::interpolate_parts(from, to, t.matrix, position).ok_or(EvalError::UnsupportedTween(id))
}

/// The color effect of `instance` at `frame`: its own, or on a motion tween blended toward the
/// next keyframe's as far as the matrix has moved, so color and motion ease together. Two
/// different styles blend through what each does to the channels, as Animate does.
pub(crate) fn tweened_color(layer: &Layer, frame: u32, instance: &Instance) -> ColorTransform {
    let from = instance.color_effect().transform();
    match motion_target(layer, frame, instance) {
        // Narrowed to f32 only here: a channel needs nothing finer.
        Some((target, t)) => from.lerp(target.color_effect().transform(), t.color as f32),
        None => from,
    }
}

/// What a motion tween shows of `instance`, the first element of `layer`'s span covering
/// `frame`, with no motion guide steering it: its matrix and its color effect part of the way to
/// the next keyframe's, as far as the tween has gone (eased). The keyframe's own when the span
/// does not tween there. `None` when the matrices cannot be blended.
pub fn tweened_instance(
    layer: &Layer,
    frame: u32,
    instance: &Instance,
) -> Option<(DAffine2, ColorEffect)> {
    let from = instance.transform().as_affine();
    let Some((target, t)) = motion_target(layer, frame, instance) else {
        return Some((from, instance.color_effect()));
    };
    let matrix = affine::interpolate_parts(from, target.transform().as_affine(), t.matrix, None)?;
    let color = instance
        .color_effect()
        .between(target.color_effect(), t.color as f32);
    Some((matrix, color))
}

/// A failed tween holds the keyframe's own matrix and records why.
pub(crate) fn hold_on_error(
    result: Result<DAffine2, EvalError>,
    keyframe: DAffine2,
    warnings: &mut Vec<String>,
) -> DAffine2 {
    result.unwrap_or_else(|error| {
        warnings.push(error.to_string());
        keyframe
    })
}

/// Whether a motion tween can start or end at `matrix`: any finite 2D affine matrix can,
/// shear and reflection included.
pub fn can_tween(matrix: DAffine2) -> bool {
    matrix.is_finite()
}
