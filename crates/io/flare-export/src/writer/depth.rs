//! Layer depth in XFL: each keyframe's `frameZDepth`, and what Animate cannot hold of a depth.
//!
//! Animate sets a depth per keyframe and tweens it only across a classic motion tween, from the
//! keyframe's value to the next keyframe's. Flare keeps depth keys by frame, so a key between two
//! keyframes, or a change inside a keyframe that is not tweened, has no place in the file.

use flare_document::{FrameSpan, Layer, Tween};

const DEPTH_EPSILON: f64 = 1e-9;

/// The `frameZDepth` of the keyframe at `start`, or `None` when it is 0 (the stage plane), which
/// Animate leaves out.
pub(super) fn frame_depth(layer: &Layer, start: u32) -> Option<f64> {
    let depth = layer.depth_at(start);
    (depth != 0.0).then_some(depth)
}

/// Whether a layer can carry depth: a camera, folder, guide or mask cannot.
pub(super) fn takes_depth(layer: &Layer) -> bool {
    !(layer.is_camera() || layer.is_folder() || layer.is_guide() || layer.is_mask())
}

/// The depth changes of `layer` that the keyframe `span` cannot hold, as messages. An empty list
/// means the file says exactly what Flare has.
pub(super) fn unwritten_changes(layer: &Layer, span: &FrameSpan) -> Vec<&'static str> {
    if !takes_depth(layer) {
        return Vec::new();
    }
    let start = span.start();
    let end = span.end();
    let z0 = layer.depth_at(start);
    let inside = || {
        layer.depth_keys().iter().filter(move |key| {
            u64::from(key.frame()) > u64::from(start) && u64::from(key.frame()) < end
        })
    };
    let mut out = Vec::new();
    if span.tween() == Tween::Linear {
        // Animate eases the depth in a straight line from this keyframe to the next, so a key
        // between them bends the line in a way the file cannot say.
        if inside().next().is_some() {
            out.push(
                "depth keys between two keyframes of a motion tween are not written; \
                 Animate eases the depth straight from one keyframe to the next",
            );
        }
    } else {
        // Animate holds a depth through a keyframe that is not tweened.
        let last = u32::try_from(end.saturating_sub(1)).unwrap_or(u32::MAX);
        let moves = (layer.depth_at(last) - z0).abs() > DEPTH_EPSILON;
        if moves || inside().any(|key| (key.depth() - z0).abs() > DEPTH_EPSILON) {
            out.push(
                "the layer's depth changes inside a keyframe that is not a motion tween; \
                 Animate holds a keyframe's depth, so the change was not written",
            );
        }
    }
    out
}
