//! The point an instance turns and scales about, Animate's transformation point. It is kept in
//! the instance's symbol space, so it moves, turns and scales with the instance; an instance
//! that has none turns about the middle of its artwork.

use emath::Pos2;
use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{Content, Document, Instance};
use glamx::{DAffine2, DVec2};

use crate::common::*;

/// Where on the stage the instance at `at` turns about at `frame`, when it has a point of its
/// own.
pub fn pivot_of(document: &Document, scene: SceneId, at: SpanRef, frame: u32) -> Option<Pos2> {
    let (instance, m) = placed(document, scene, at, frame)?;
    let on_stage = m.transform_point2(instance.pivot()?.as_vec());
    Some(Pos2::new(on_stage.x as f32, on_stage.y as f32))
}

/// Gives the instance at `at` the point `to` (on the stage at `frame`) to turn and scale about,
/// or with `None` takes it back to the middle. `None` when the span is not an instance, it is
/// scaled to nothing, the point is not finite, or nothing changes.
pub fn set_pivot(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    frame: u32,
    to: Option<DVec2>,
) -> Option<Vec<Command>> {
    let (instance, m) = placed(document, scene, at, frame)?;
    let pivot = match to {
        Some(stage) => {
            if m.matrix2.determinant().abs() < 1e-12 {
                return None;
            }
            let local = m.inverse().transform_point2(stage);
            Some(DocumentPoint::new(local.x, local.y).ok()?)
        }
        None => None,
    };
    if pivot == instance.pivot() {
        return None;
    }
    let changed = instance.clone().with_pivot(pivot);
    replace_element(document, scene, at, Content::Instance(changed))
}

/// The instance at `at` and where it is drawn at `frame`: mid-tween where the tween has it, and
/// on a layer that follows another, where that layer is drawn.
fn placed(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    frame: u32,
) -> Option<(&Instance, DAffine2)> {
    let span = find_span(document, scene, at)?;
    let Some(Content::Instance(instance)) = span.element(at.element) else {
        return None;
    };
    let inside = frame > span.start()
        && u64::from(frame) < u64::from(span.start()) + u64::from(span.duration().get());
    let tweened = inside && span.tween() != flare_document::Tween::None;
    let evaluated = tweened
        .then(|| flare_eval::evaluate_frame_without_camera(document, scene, frame).ok())
        .flatten()
        .and_then(|state| {
            state
                .placed
                .iter()
                .find(|p| p.path == [instance.id()])
                .map(|p| p.transform)
        });
    if let Some(m) = evaluated {
        return Some((instance, m));
    }
    let timeline = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)?
        .timeline();
    let link = flare_eval::link_matrix(timeline, at.layer, frame);
    Some((instance, link * instance.transform().as_affine()))
}

#[cfg(test)]
#[path = "pivot_tests.rs"]
mod tests;
