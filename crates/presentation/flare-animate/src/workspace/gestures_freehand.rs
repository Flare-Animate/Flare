//! The shapes a freehand Pencil or Brush stroke makes, once let go: a smoothed line, or the same
//! line taking its width from the pressure of the pen.

use flare_core::{Rgba8, ShapeId};
use flare_document::{Shape, Stroke as ShapeStroke};
use flare_input::InputSample;

use super::*;

impl Workspace {
    pub(super) fn pencil_shape(
        &self,
        samples: &[InputSample],
        tolerance: f32,
    ) -> Result<Option<Shape>, String> {
        if self.pencil_follows_pressure(samples) {
            return self.pressed_pencil_shape(samples, tolerance);
        }
        let points: Vec<Pos2> = samples
            .iter()
            .map(|s| Pos2::new(s.x as f32, s.y as f32))
            .collect();
        let Some(path) =
            flare_tools::stroke_mode::pencil_path(self.paint.pencil_mode, &points, tolerance)
        else {
            return Ok(None);
        };
        let c = self.paint.stroke_color.to_array();
        let stroke = ShapeStroke::new(
            f64::from(self.paint.stroke_width),
            Rgba8::new(c[0], c[1], c[2], c[3]),
        )
        .map_err(|e| e.to_string())?
        .with_cap(self.paint.stroke_cap)
        .with_join(self.paint.stroke_join)
        .with_style(self.paint.stroke_style);
        Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
            .map(|shape| Some(shape.with_stroke(stroke)))
            .map_err(|e| e.to_string())
    }

    /// Whether the Pencil line through `samples` is drawn as a pressed outline: the Pencil follows
    /// pressure, a pen drew it, and the line is solid (a dashed or drawn style is a stroke of one
    /// width, so it keeps that).
    pub(super) fn pencil_follows_pressure(&self, samples: &[InputSample]) -> bool {
        self.tool == Tool::Pencil
            && self.paint.stroke_style == flare_document::StrokeStyle::Solid
            && self.pencil_pressure.applies(samples)
    }

    /// A Pencil line under a pen: the outline of a fine line whose width follows the pressure,
    /// filled with the stroke color.
    fn pressed_pencil_shape(
        &self,
        samples: &[InputSample],
        tolerance: f32,
    ) -> Result<Option<Shape>, String> {
        let Some(path) = self
            .pencil_pressure
            .stroke(f64::from(self.paint.stroke_width))
            .outline(samples, f64::from(tolerance))
        else {
            return Ok(None);
        };
        let c = self.paint.stroke_color.to_array();
        Shape::new(ShapeId::new(), path, Rgba8::new(c[0], c[1], c[2], c[3]))
            .map(Some)
            .map_err(|e| e.to_string())
    }

    /// The Paint Brush's line through `samples`: a stroke in the stroke colour, as wide as the
    /// Paint Brush's settings at the pen's pressure, that the Width tool can reshape afterwards.
    pub(super) fn paint_brush_shape(
        &self,
        samples: &[InputSample],
        tolerance: f64,
    ) -> Result<Option<Shape>, String> {
        let c = self.paint.stroke_color.to_array();
        flare_tools::paint_brush::paint_stroke_shape(
            &self.paint_brush.stroke(),
            samples,
            Rgba8::new(c[0], c[1], c[2], c[3]),
            1.0,
            tolerance,
        )
        .map_err(|e| e.to_string())
    }

    pub(super) fn brush_shape(
        &self,
        samples: &[InputSample],
        tolerance: f64,
    ) -> Result<Option<Shape>, String> {
        let c = self.paint.fill.to_array();
        flare_tools::brush::stroke_shape(
            &self.brush_shelf.stroke(f64::from(self.brush_size)),
            samples,
            Rgba8::new(c[0], c[1], c[2], c[3]),
            self.brush_shelf.flow(),
            tolerance,
        )
        .map_err(|e| e.to_string())
    }
}
