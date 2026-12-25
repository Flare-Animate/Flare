//! The artwork a selection can line up with: what is on the frame, on the layers that show.

use emath::Rect;
use flare_core::SceneId;
use flare_document::{Content, Document};

use super::MAX_TARGETS;
use crate::common::*;

/// The bounds of every element on a visible layer at `frame`, except the `exclude`d ones (the
/// selection itself). Folders, guide and camera layers and masks never show as artwork, so they
/// are not targets. At most [`MAX_TARGETS`] are returned.
pub fn align_targets(
    document: &Document,
    scene: SceneId,
    frame: u32,
    exclude: &[SpanRef],
) -> Vec<Rect> {
    let Some(timeline) = scene_timeline(document, scene) else {
        return Vec::new();
    };
    let refs: Vec<SpanRef> = timeline
        .layers()
        .iter()
        .filter(|layer| {
            layer.is_visible()
                && !layer.is_folder()
                && !layer.is_guide()
                && !layer.is_camera()
                && !layer.is_mask()
        })
        .filter_map(|layer| Some((layer, layer.span_at(frame)?)))
        .flat_map(|(layer, span)| {
            span.elements()
                .enumerate()
                .filter(|(_, content)| !matches!(content, Content::Empty))
                .map(|(element, _)| SpanRef {
                    layer: layer.id(),
                    start: span.start(),
                    element,
                })
                .collect::<Vec<_>>()
        })
        .filter(|at| !exclude.contains(at))
        .take(MAX_TARGETS)
        .collect();
    spans_bounds_at(document, scene, &refs, frame)
}
