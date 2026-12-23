//! The Paint Bucket, Ink Bottle and Eyedropper, and the fill and stroke controls: repainting a
//! shape, and taking a shape's paint to paint with.

use flare_commands::Command;
use flare_core::{DocumentPoint, Rgba8, SceneId};
use flare_document::{
    Content, Document, Gradient, GradientKind, GradientStop, Shape, Spread, Stroke,
};

use crate::common::*;

pub mod area;
mod fill_spec;
mod gap;
pub mod gradient_transform;
mod place;
mod recolor;

pub use fill_spec::{
    FillError, FillSpec, MAX_FILL_BITMAP_PIXELS, angled_points, painted_shape, parse_kind,
    parse_matrix, parse_point, parse_spread, parse_stop, set_fill,
};
pub use gap::{GapSize, MAX_GAP};
pub use place::{area_shape, pour_above, pour_under};
pub use recolor::recolor;

/// The span's shape repainted: `fill` replaces the solid fill (dropping a gradient) and `stroke`
/// replaces the outline (`Some(None)` removes it). `None` when the span holds no shape or the
/// paint would not change.
pub fn restyle(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    fill: Option<Rgba8>,
    stroke: Option<Option<Stroke>>,
) -> Option<Vec<Command>> {
    let span = find_span(document, scene, at)?;
    let Some(Content::Shape(shape)) = span.element(at.element) else {
        return None;
    };
    let mut painted = shape.clone();
    if let Some(fill) = fill {
        painted = painted.with_fill(fill);
    }
    if let Some(stroke) = stroke {
        painted = painted.restroked(stroke);
    }
    if painted == *shape {
        return None;
    }
    replace_element(document, scene, at, Content::Shape(painted))
}

/// The fill the Paint Bucket pours.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    Solid(Rgba8),
    /// A linear gradient across the whole shape, left to right or top to bottom, as the drawing
    /// tools lay one across what they draw.
    Linear {
        start: Rgba8,
        end: Rgba8,
        vertical: bool,
    },
    /// A gradient of any kind with its stops, across the whole shape: a radial one is centred on
    /// the shape and reaches its side (`vertical` is ignored).
    Stops {
        kind: GradientKind,
        spread: Spread,
        stops: Vec<GradientStop>,
        vertical: bool,
    },
}

/// The span's shape filled with `fill`, keeping its outline. `None` when the span holds no
/// shape or the fill would not change; a gradient over a shape with no width (or height, for a
/// vertical one) falls back to its start color, which is all that could show.
pub fn fill(document: &Document, scene: SceneId, at: SpanRef, fill: Fill) -> Option<Vec<Command>> {
    let (start, end, vertical) = match fill {
        Fill::Solid(color) => return restyle(document, scene, at, Some(color), None),
        Fill::Linear {
            start,
            end,
            vertical,
        } => (start, end, vertical),
        Fill::Stops {
            kind,
            spread,
            stops,
            vertical,
        } => return fill_with_stops(document, scene, at, kind, spread, &stops, vertical),
    };
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return None;
    };
    let Some(gradient) = gradient_across(shape, start, end, vertical) else {
        return restyle(document, scene, at, Some(start), None);
    };
    let painted = shape.clone().with_fill(start).with_gradient(gradient);
    if painted == *shape {
        return None;
    }
    replace_element(document, scene, at, Content::Shape(painted))
}

fn fill_with_stops(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    kind: GradientKind,
    spread: Spread,
    stops: &[GradientStop],
    vertical: bool,
) -> Option<Vec<Command>> {
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return None;
    };
    let Some(gradient) = gradient_over(shape, kind, spread, stops, vertical) else {
        let first = stops.first()?.color();
        return restyle(document, scene, at, Some(first), None);
    };
    let painted = shape
        .clone()
        .with_fill(stops[0].color())
        .with_gradient(gradient);
    if painted == *shape {
        return None;
    }
    replace_element(document, scene, at, Content::Shape(painted))
}

/// A gradient of `kind` over `shape`'s outline: linear from its left (or top) edge to the other,
/// or radial from its middle out to its sides. `None` when the shape has no width to run across.
pub(crate) fn gradient_over(
    shape: &Shape,
    kind: GradientKind,
    spread: Spread,
    stops: &[GradientStop],
    vertical: bool,
) -> Option<Gradient> {
    let half = shape.stroke().map_or(0.0, |s| s.width() as f32 / 2.0);
    let bounds = shape_bounds(shape)?.shrink(half);
    let (x0, y0) = (f64::from(bounds.min.x), f64::from(bounds.min.y));
    let (x1, y1) = (f64::from(bounds.max.x), f64::from(bounds.max.y));
    let (from, to) = match kind {
        GradientKind::Linear if vertical => ((x0, y0), (x0, y1)),
        GradientKind::Linear => ((x0, y0), (x1, y0)),
        GradientKind::Radial => {
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            ((cx, cy), (x1, cy))
        }
    };
    let from = DocumentPoint::new(from.0, from.1).ok()?;
    let to = DocumentPoint::new(to.0, to.1).ok()?;
    Gradient::new(kind, from, to, spread, stops).ok()
}

/// A gradient from one side of `shape`'s outline to the other, in its own coordinates.
pub(crate) fn gradient_across(
    shape: &Shape,
    start: Rgba8,
    end: Rgba8,
    vertical: bool,
) -> Option<Gradient> {
    // The bounds count half the stroke; the gradient spans the outline itself.
    let half = shape.stroke().map_or(0.0, |s| s.width() as f32 / 2.0);
    let bounds = shape_bounds(shape)?.shrink(half);
    let (x0, y0) = (f64::from(bounds.min.x), f64::from(bounds.min.y));
    let to = if vertical {
        (x0, f64::from(bounds.max.y))
    } else {
        (f64::from(bounds.max.x), y0)
    };
    let from = DocumentPoint::new(x0, y0).ok()?;
    let to = DocumentPoint::new(to.0, to.1).ok()?;
    Gradient::linear(from, to, start, end).ok()
}

/// What the Eyedropper takes from a shape.
#[derive(Debug, Clone, PartialEq)]
pub enum Sample {
    /// The fill: its solid color, or the gradient it is painted with.
    Fill(Rgba8, Option<Gradient>),
    /// The whole stroke: color, width, caps, joins and style.
    Stroke(Stroke),
}

/// What the Eyedropper takes from `shape` where it was clicked: the stroke when the click is on
/// it (or anywhere on the shape with `stroke_only`), the fill when it is on a fill that shows.
/// `None` means the shape has nothing there to take, and what is under it should be asked.
pub fn sample(shape: &Shape, on_stroke: bool, on_fill: bool, stroke_only: bool) -> Option<Sample> {
    if let Some(stroke) = shape.stroke()
        && (on_stroke || stroke_only)
    {
        return Some(Sample::Stroke(stroke));
    }
    (on_fill && !stroke_only).then(|| Sample::Fill(shape.fill(), shape.gradient()))
}

/// Whether a gradient runs more down than across, as the fill controls' Vertical choice.
pub fn runs_vertically(gradient: &Gradient) -> bool {
    let (from, to) = (gradient.from().as_vec(), gradient.to().as_vec());
    (to.y - from.y).abs() > (to.x - from.x).abs()
}

#[cfg(test)]
mod area_tests;
#[cfg(test)]
mod gap_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod tests;
