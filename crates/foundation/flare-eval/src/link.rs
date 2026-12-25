//! Layer parenting: where a layer that follows another is drawn. See
//! `flare_document::LayerLink`.

use flare_core::LayerId;
use flare_document::{Content, Layer, MAX_LINK_DEPTH, Shape, Timeline};
use glamx::DAffine2;

use super::tweened;

/// What `timeline`'s layer `layer` is drawn through at `frame` because it follows another layer:
/// the followed instance's matrix now, after the one it had when the link was made is undone.
/// The identity for a layer that follows none, or whose followed layer shows no instance.
pub fn link_matrix(timeline: &Timeline, layer: LayerId, frame: u32) -> DAffine2 {
    let layers = timeline.layers();
    layers
        .iter()
        .position(|l| l.id() == layer)
        .map_or(DAffine2::IDENTITY, |index| of(layers, index, frame))
}

/// [`link_matrix`] for the layer at `index` in `layers`.
pub(crate) fn of(layers: &[Layer], index: usize, frame: u32) -> DAffine2 {
    at_depth(layers, index, frame, 0)
}

/// Where the first instance on the layer at `index` sits at `frame`, its own link included:
/// what a layer that follows it moves with. `None` when it shows no instance there.
pub fn followed_instance(layers: &[Layer], index: usize, frame: u32) -> Option<DAffine2> {
    instance_at(layers, index, frame, 0)
}

fn at_depth(layers: &[Layer], index: usize, frame: u32, depth: usize) -> DAffine2 {
    let Some(link) = layers.get(index).and_then(Layer::link) else {
        return DAffine2::IDENTITY;
    };
    if depth >= MAX_LINK_DEPTH {
        return DAffine2::IDENTITY;
    }
    let Some(followed) = layers
        .iter()
        .position(|l| l.id() == link.layer())
        .filter(|&found| found != index)
    else {
        return DAffine2::IDENTITY;
    };
    let bind = link.bind().as_affine();
    match instance_at(layers, followed, frame, depth + 1) {
        Some(now) if bind.matrix2.determinant().abs() > 1e-12 => now * bind.inverse(),
        _ => DAffine2::IDENTITY,
    }
}

fn instance_at(layers: &[Layer], index: usize, frame: u32, depth: usize) -> Option<DAffine2> {
    let layer = layers.get(index)?;
    let span = layer.span_at(frame)?;
    let Content::Instance(instance) = span.content() else {
        return None;
    };
    // A bad tween holds the keyframe; the layer's own drawing says so.
    let local = tweened(layer, frame, instance, guide_over(layers, index, frame))
        .unwrap_or_else(|_| instance.transform().as_affine());
    Some(at_depth(layers, index, frame, depth) * local)
}

/// The path of the visible motion guide right above the layer at `index`, if any.
pub(crate) fn guide_over(layers: &[Layer], index: usize, frame: u32) -> Option<&Shape> {
    index
        .checked_sub(1)
        .map(|above| &layers[above])
        .filter(|above| above.is_guide() && above.is_visible())
        .and_then(|above| above.span_at(frame))
        .and_then(|span| match span.content() {
            Content::Shape(shape) => Some(shape),
            _ => None,
        })
}
