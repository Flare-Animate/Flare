//! Deformers in a frame: a keyframe's bends everything the keyframe holds, in the layer's space;
//! an instance's bends its symbol's artwork, in the symbol's space. On a tween the pose goes
//! point by point toward the next keyframe's, as the matrix does.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use flare_document::{
    Content, Deformer, FrameSpan, Instance, Layer, MAX_LINK_DEPTH, Tween, deform,
};
use glamx::DAffine2;

use crate::{Frame, link, morph};

/// The pose a deformer has `t` of the way from `from` to `to`, either of which may be missing:
/// a missing one is the other at rest, so a keyframe without a deformer is undeformed and the
/// tween straightens out toward it (or bends in from it).
fn between<'d>(
    from: Option<&'d Deformer>,
    to: Option<&Deformer>,
    t: f64,
) -> Option<Cow<'d, Deformer>> {
    match (from, to) {
        (None, None) => None,
        (Some(from), None) => Some(Cow::Owned(from.between(&from.rest(), t))),
        (None, Some(to)) => Some(Cow::Owned(to.rest().between(to, t))),
        (Some(from), Some(to)) if t > 0.0 => Some(Cow::Owned(from.between(to, t))),
        (Some(from), Some(_)) => Some(Cow::Borrowed(from)),
    }
}

/// How far along `span` frame `frame` is, eased as the span's tween is.
fn fraction(span: &FrameSpan, frame: u32) -> f64 {
    morph::span_fraction(
        span,
        f64::from(frame.saturating_sub(span.start())) / f64::from(span.duration().get()),
    )
}

/// The deformer of `layer`'s keyframe `span` at `frame`: its own, or on a tween part of the
/// way toward the next keyframe's.
pub(crate) fn of_span<'l>(
    layer: &'l Layer,
    span: &'l FrameSpan,
    frame: u32,
) -> Option<Cow<'l, Deformer>> {
    let own = span.deformer();
    if span.tween() == Tween::None || frame == span.start() {
        return own.map(Cow::Borrowed);
    }
    let Some(next) = layer.span_at_start(span.end()) else {
        return own.map(Cow::Borrowed);
    };
    between(own, next.deformer(), fraction(span, frame))
}

/// The deformer of `instance`, the element `index` of `layer`'s span at `frame`: its own, or for
/// the first element on a motion tween, part of the way toward the next keyframe's instance's.
pub(crate) fn of_instance<'i>(
    layer: &Layer,
    frame: u32,
    instance: &'i Instance,
    index: usize,
) -> Option<Cow<'i, Deformer>> {
    let own = instance.deformer();
    if index != 0 {
        return own.map(Cow::Borrowed);
    }
    let Some(span) = layer.span_at(frame) else {
        return own.map(Cow::Borrowed);
    };
    if span.tween() != Tween::Linear || frame == span.start() {
        return own.map(Cow::Borrowed);
    }
    let Some(Content::Instance(target)) = layer.span_at_start(span.end()).map(FrameSpan::content)
    else {
        return own.map(Cow::Borrowed);
    };
    if target.symbol() != instance.symbol() {
        return own.map(Cow::Borrowed);
    }
    between(own, target.deformer(), fraction(span, frame))
}

/// What a motion tween shows of `instance`'s deformer at `frame` (see [`of_instance`]), for a
/// keyframe made in the middle of the tween.
pub fn tweened_deformer(layer: &Layer, frame: u32, instance: &Instance) -> Option<Deformer> {
    of_instance(layer, frame, instance, 0).map(Cow::into_owned)
}

/// What a tween shows of keyframe `span`'s deformer at `frame` (see [`of_span`]), for a
/// keyframe made in the middle of the tween.
pub fn tweened_span_deformer(layer: &Layer, span: &FrameSpan, frame: u32) -> Option<Deformer> {
    of_span(layer, span, frame).map(Cow::into_owned)
}

/// Bends the shapes drawn from `shapes` on, in `out`, by `deformer`, which works in the space
/// `space` takes into the scene. Pictures cannot be bent and keep their shape; one is said.
pub(crate) fn bend(
    out: &mut Frame<'_>,
    (shapes, bitmaps): (usize, usize),
    space: DAffine2,
    deformer: &Deformer,
) {
    if deformer.is_rest() || out.shapes.len() <= shapes && out.bitmaps.len() <= bitmaps {
        return;
    }
    if space.matrix2.determinant().abs() < 1e-12 {
        return;
    }
    let into = space.inverse();
    let mapper = deformer.mapper();
    let pose = deformer.fingerprint();
    for drawn in &mut out.shapes[shapes..] {
        let to_space = into * drawn.transform;
        let Some(bent) = deform::deform_shape(&drawn.shape, to_space, &mapper) else {
            out.warnings.push(format!(
                "a shape could not be bent by its deformer: it would have more than {} pieces",
                flare_document::MAX_SEGMENTS
            ));
            continue;
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (drawn.phase, pose).hash(&mut hasher);
        for value in to_space.to_cols_array() {
            value.to_bits().hash(&mut hasher);
        }
        drawn.shape = Cow::Owned(bent);
        drawn.transform = space;
        // Never 0, which stands for the document's own shape.
        drawn.phase = hasher.finish().max(1);
    }
    if out.bitmaps.len() > bitmaps {
        out.warnings
            .push("pictures are not bent by a deformer; only drawings are".to_owned());
    }
}

/// Bends what the layer at `index` drew from `started` on by the deformers of the layers it
/// follows, nearest first: a parent's Asset Warp or Bend Line on its instance, then on its
/// keyframe, bends its children as it bends itself, and a grandparent's bends both.
pub(crate) fn bend_by_followed(
    out: &mut Frame<'_>,
    started: (usize, usize),
    layers: &[Layer],
    index: usize,
    frame: u32,
    parent: DAffine2,
) {
    let mut at = index;
    for _ in 0..MAX_LINK_DEPTH {
        let Some(followed) = layers
            .get(at)
            .and_then(Layer::link)
            .and_then(|link| layers.iter().position(|l| l.id() == link.layer()))
            .filter(|&found| found != at)
        else {
            return;
        };
        let layer = &layers[followed];
        let Some(span) = layer.span_at(frame) else {
            return;
        };
        if let Content::Instance(instance) = span.content()
            && let Some(deformer) = of_instance(layer, frame, instance, 0)
            && let Some(placed) = link::followed_instance(layers, followed, frame)
        {
            bend(out, started, parent * placed, &deformer);
        }
        if let Some(deformer) = of_span(layer, span, frame) {
            bend(
                out,
                started,
                parent * link::of(layers, followed, frame),
                &deformer,
            );
        }
        at = followed;
    }
}
