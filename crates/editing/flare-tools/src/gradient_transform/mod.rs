//! Gradient Transform: where a gradient or a picture fill lies on its shape. Its handles are the
//! two ends of a gradient (a radial one's centre and the point on its edge) and the origin of a
//! picture fill. Dragging a handle moves that point and keeps everything else about the fill (its
//! colours, stops, spread, the picture and whether it tiles), as one undo step.

#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::Transform2D;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{BitmapFill, Content, Document, Gradient, Shape};
use glamx::{DAffine2, DVec2};

use crate::common::{SpanRef, find_element, replace_element};

/// A point of a fill that can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// A gradient's start (a radial one's centre).
    Start,
    /// A gradient's end (a radial one's point on its edge).
    End,
    /// A picture fill's origin.
    Picture,
}

/// Why a handle cannot be moved there.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GradientTransformError {
    #[error("select a shape with a gradient or a picture fill")]
    NoFill,
    #[error("the two ends of a gradient cannot be the same point")]
    SamePoint,
    #[error("a picture's origin can only be dragged on a shape filled with a picture")]
    NotPicture,
}

/// The shape `at` names, when it has a gradient or a picture fill to move.
fn filled(document: &Document, scene: SceneId, at: SpanRef) -> Option<&Shape> {
    match find_element(document, scene, at)? {
        Content::Shape(shape) if shape.gradient().is_some() || shape.bitmap_fill().is_some() => {
            Some(shape)
        }
        _ => None,
    }
}

/// Where each handle of the fill of `at` is, on the stage. Empty when the element has no gradient
/// and no picture fill.
pub fn handles(document: &Document, scene: SceneId, at: SpanRef) -> Vec<(Handle, DVec2)> {
    let Some(shape) = filled(document, scene, at) else {
        return Vec::new();
    };
    if let Some(gradient) = shape.gradient() {
        return vec![
            (Handle::Start, gradient.from().as_vec()),
            (Handle::End, gradient.to().as_vec()),
        ];
    }
    match shape.bitmap_fill() {
        Some(fill) => vec![(Handle::Picture, fill.transform().as_affine().translation)],
        None => Vec::new(),
    }
}

/// The batch that moves `handle` of the fill of `at` to `to` (on the stage), as one undo step.
pub fn move_handle(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    handle: Handle,
    to: DocumentPoint,
) -> Result<Vec<Command>, GradientTransformError> {
    let shape = filled(document, scene, at).ok_or(GradientTransformError::NoFill)?;
    let moved = match handle {
        Handle::Start | Handle::End => {
            let gradient = shape.gradient().ok_or(GradientTransformError::NoFill)?;
            let (from, end) = match handle {
                Handle::Start => (to, gradient.to()),
                _ => (gradient.from(), to),
            };
            if from == end {
                return Err(GradientTransformError::SamePoint);
            }
            let stops = gradient.stops();
            let rebuilt = Gradient::new(gradient.kind(), from, end, gradient.spread(), stops)
                .map_err(|_| GradientTransformError::SamePoint)?;
            shape.clone().with_gradient(rebuilt)
        }
        Handle::Picture => {
            let fill = shape
                .bitmap_fill()
                .ok_or(GradientTransformError::NotPicture)?;
            let matrix = fill.transform().as_affine();
            let target = to.as_vec();
            let shifted = DAffine2::from_translation(target - matrix.translation) * matrix;
            let transform =
                Transform2D::new(shifted).map_err(|_| GradientTransformError::NotPicture)?;
            let refit = BitmapFill::new(fill.bitmap(), transform, fill.tiled(), fill.smooth())
                .map_err(|_| GradientTransformError::NotPicture)?;
            shape.clone().with_bitmap_fill(refit)
        }
    };
    replace_element(document, scene, at, Content::Shape(moved))
        .ok_or(GradientTransformError::NoFill)
}
