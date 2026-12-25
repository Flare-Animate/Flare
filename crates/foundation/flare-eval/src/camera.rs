//! Where the camera is at a frame, and the picture it takes.

use flare_document::{Camera, Content, Document, Layer, Stage, Timeline, Tween};
use glamx::DAffine2;

use super::morph;

/// The camera a camera layer holds at `frame`: its keyframe's, or between two keyframes when a
/// motion tween runs from one to the next. `None` before the layer's first keyframe, after its
/// last, and on a keyframe that is empty.
pub fn camera_at(layer: &Layer, frame: u32) -> Option<Camera> {
    let span = layer.span_at(frame)?;
    let Content::Camera(camera) = span.content() else {
        return None;
    };
    if span.tween() == Tween::Linear
        && let Some(Content::Camera(next)) = layer.span_at_start(span.end()).map(|n| n.content())
    {
        let t = morph::span_fraction(
            span,
            f64::from(frame - span.start()) / f64::from(span.duration().get()),
        );
        return Some(camera.lerp(next, t));
    }
    Some(*camera)
}

/// The scene's camera at a frame and the stage it looks at: what the picture is taken with, and
/// how each layer is seen through it (at its depth, or attached to the camera).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lens {
    camera: Camera,
    stage: Stage,
}

impl Lens {
    /// The lens of the timeline's visible camera layer at `frame`, `None` when there is none or
    /// it has nothing at the frame.
    pub(crate) fn of(document: &Document, timeline: &Timeline, frame: u32) -> Option<Self> {
        let layer = timeline
            .layers()
            .iter()
            .find(|layer| layer.is_camera() && layer.is_visible())?;
        Some(Self {
            camera: camera_at(layer, frame)?,
            stage: document.stage(),
        })
    }

    /// The picture as a whole: what the camera does to everything (a layer at depth 0).
    pub(crate) fn view(&self) -> DAffine2 {
        self.camera.view(&self.stage)
    }

    /// How `layer` is seen at `frame`, `None` when the camera has passed it and it is not drawn.
    pub(crate) fn layer_view(&self, layer: &Layer, frame: u32) -> Option<DAffine2> {
        self.camera.layer_view(&self.stage, layer, frame)
    }
}

/// What to apply to a scene's timeline at `frame` to get the camera's picture: the identity
/// when the timeline has no camera layer, the layer is hidden, or it has nothing at the frame.
pub fn camera_view(document: &Document, timeline: &Timeline, frame: u32) -> DAffine2 {
    Lens::of(document, timeline, frame).map_or(DAffine2::IDENTITY, |lens| lens.view())
}
