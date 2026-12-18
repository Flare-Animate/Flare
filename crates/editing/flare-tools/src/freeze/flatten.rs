//! A frame's shapes as plain elements of one keyframe: what a deformed keyframe freezes into.

use flare_core::{InstanceId, ShapeId, Transform2D};
use flare_document::{BitmapInstance, Content, Shape, Stroke};
use flare_eval::Frame;
use glamx::DAffine2;

use crate::common::transform_shape_as;

/// What `frame` draws as elements of one keyframe, bottom first: each shape with a fresh
/// identity, already bent and colored, and each picture, mapped by `into_layer` from where the
/// frame drew them into the layer's space (the inverse of what the layer is drawn through).
/// Symbols are broken apart into what they draw. Masks inside symbols are not kept.
pub fn flatten(frame: &Frame<'_>, into_layer: DAffine2) -> Vec<Content> {
    let mut out = Vec::with_capacity(frame.shapes.len() + frame.bitmaps.len());
    let mut bitmaps = frame.bitmaps.iter().peekable();
    for (index, drawn) in frame.shapes.iter().enumerate() {
        while let Some(picture) = bitmaps.next_if(|b| b.after_shapes <= index) {
            out.extend(picture_at(picture, into_layer));
        }
        let matrix = into_layer * drawn.transform;
        if let Some(shape) = transform_shape_as(&drawn.shape, ShapeId::new(), matrix) {
            out.push(Content::Shape(scaled_stroke(shape, matrix)));
        }
    }
    for picture in bitmaps {
        out.extend(picture_at(picture, into_layer));
    }
    out
}

fn picture_at(picture: &flare_eval::DrawnBitmap<'_>, into_layer: DAffine2) -> Option<Content> {
    let transform = Transform2D::new(into_layer * picture.transform).ok()?;
    Some(Content::Bitmap(
        BitmapInstance::new(InstanceId::new(), picture.bitmap.id(), transform)
            .with_opacity(picture.opacity),
    ))
}

/// A line drawn through `matrix` grows with it, so a shape that takes the matrix into its points
/// takes it into its line width too, by the matrix's mean scale.
fn scaled_stroke(shape: Shape, matrix: DAffine2) -> Shape {
    let Some(stroke) = shape.stroke() else {
        return shape;
    };
    let scale = matrix.matrix2.determinant().abs().sqrt();
    if !scale.is_finite() || (scale - 1.0).abs() < 1e-9 {
        return shape;
    }
    match Stroke::new_with_opacity(stroke.width() * scale, stroke.color(), stroke.opacity()) {
        Ok(wider) => {
            let wider = wider
                .with_cap(stroke.cap())
                .with_join(stroke.join())
                .with_style(stroke.style())
                .with_brush(stroke.brush());
            shape.restroked(Some(wider))
        }
        Err(_) => shape,
    }
}
