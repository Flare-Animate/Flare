//! One Paint Brush stroke as a line shape: the centre line, a stroke of the brush's width in the
//! paint colour, and the width profile that follows the pressure and tapers.

use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{PathSegment, Shape, ShapeError, Stroke};
use flare_input::InputSample;
use glamx::DVec2;

use super::profile::{cumulative, factors_along, width_profile};
use crate::brush::BrushStroke;

/// The centre line of a Paint Brush stroke, and the width factor at each of its points (as a
/// fraction of the full width), for drawing the line before it is laid.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintLine {
    pub centre: Vec<DVec2>,
    pub factors: Vec<f64>,
}

/// The centre line `brush` draws through `samples`, simplified to within `tolerance`, with its
/// width factors; `None` for a click or a width that is not positive.
pub fn paint_line(
    brush: &BrushStroke,
    samples: &[InputSample],
    tolerance: f64,
) -> Option<PaintLine> {
    let sides = brush.sides(samples, tolerance)?;
    if sides.centre.len() < 2 {
        return None;
    }
    let spine = BrushStroke::spine(samples);
    let factors = brush.width_factors(&spine);
    let places = cumulative(sides.centre.iter().map(|p| (p.x, p.y)));
    let along = factors_along(&spine, &factors, &places);
    Some(PaintLine {
        centre: sides.centre,
        factors: along,
    })
}

/// The line the Paint Brush lays through `samples` in `color`, `flow` (0 to 1) its opacity, its
/// centre line simplified to within `tolerance`; `None` for a click (no movement) or a width that
/// is not positive.
pub fn paint_stroke_shape(
    brush: &BrushStroke,
    samples: &[InputSample],
    color: Rgba8,
    flow: f32,
    tolerance: f64,
) -> Result<Option<Shape>, ShapeError> {
    let Some(line) = paint_line(brush, samples, tolerance) else {
        return Ok(None);
    };
    let spine = BrushStroke::spine(samples);
    let profile = width_profile(&spine, &brush.width_factors(&spine));
    let mut path = Vec::with_capacity(line.centre.len());
    for (i, p) in line.centre.iter().enumerate() {
        let point = DocumentPoint::new(p.x, p.y).map_err(|_| ShapeError::InvalidStrokeWidth)?;
        path.push(if i == 0 {
            PathSegment::MoveTo(point)
        } else {
            PathSegment::LineTo(point)
        });
    }
    let flow = if flow.is_finite() {
        f64::from(flow.clamp(0.0, 1.0))
    } else {
        1.0
    };
    let stroke = Stroke::new_with_opacity(brush.width, color, flow)?;
    // The fill is clear: the line is painted by its stroke alone.
    let shape = Shape::new(
        ShapeId::new(),
        path,
        Rgba8::new(color.r, color.g, color.b, 0),
    )?
    .with_stroke(stroke);
    Ok(Some(match profile {
        Some(profile) => shape.with_width(profile),
        None => shape,
    }))
}
