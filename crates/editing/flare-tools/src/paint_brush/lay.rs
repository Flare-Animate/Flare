//! Laying Paint Brush lines on a layer: the same batch the Brush's `lay_strokes` makes, one undo
//! step above what is there. The Paint Brush has no modes: its lines are drawn over everything.

use flare_document::Document;
use flare_input::InputSample;

use super::paint_stroke_shape;
use crate::brush::{
    BrushStroke, LayPlan, LayRefusal, Paint, Placement, check_strokes, steady_and_guide,
};
use crate::drawing::draw_shapes;

/// The commands that lay `strokes` as Paint Brush lines with `brush` and `paint` at `placement`,
/// one batch and so one undo step. The line's colour, opacity, steadying and tolerance come from
/// `paint`; its `mode` is not used. Clicks are skipped and listed; the limits and refusals are
/// [`crate::brush::lay_strokes`]'s.
pub fn lay_paint_strokes(
    document: &Document,
    placement: Placement,
    brush: &BrushStroke,
    paint: Paint,
    strokes: &[Vec<InputSample>],
) -> Result<LayPlan, LayRefusal> {
    check_strokes(strokes)?;
    let mut shapes = Vec::with_capacity(strokes.len());
    let mut skipped = Vec::new();
    for (index, stroke) in strokes.iter().enumerate() {
        let samples = steady_and_guide(stroke, &paint);
        match paint_stroke_shape(brush, &samples, paint.color, paint.flow, paint.tolerance) {
            Ok(Some(shape)) => shapes.push(shape.merged(placement.merge)),
            Ok(None) => skipped.push(index),
            Err(error) => return Err(LayRefusal::Shape { index, error }),
        }
    }
    if shapes.is_empty() {
        return Err(LayRefusal::NothingDrawn);
    }
    let draw = draw_shapes(
        document,
        placement.scene,
        placement.target,
        placement.frame,
        placement.duration,
        shapes,
        "Layer 1",
    )
    .map_err(LayRefusal::Draw)?;
    Ok(LayPlan { draw, skipped })
}
