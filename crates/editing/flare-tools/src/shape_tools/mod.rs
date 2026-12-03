//! The Oval, PolyStar and Pen tools without a mouse: the shapes the desktop app draws by
//! dragging and clicking, made from numbers, so the command line and the MCP server draw the same
//! ones. Everything is checked (finite, sized, bounded) and nothing is panicked on.

use emath::Pos2;
use flare_core::{Rgba8, ShapeId};
use flare_document::{PathSegment, Shape, Stroke};
use thiserror::Error;

use crate::pen::{MAX_POINTS, PenPath, Press};

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests;

/// The fewest and most corners (or points of a star) a PolyStar has.
pub const SIDES: (u32, u32) = (3, 64);
/// The range of a star's inner radius, as a fraction of its outer one.
pub const INNER: (f64, f64) = (0.05, 0.95);
/// The largest coordinate or size taken, so no product can overflow.
pub const MAX_COORD: f64 = 1.0e7;

/// Why a shape could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ShapeToolError {
    #[error("every coordinate must be a finite number within +-10,000,000")]
    NotFinite,
    #[error("an oval needs a width and a height above zero")]
    NoSize,
    #[error("a polystar needs a radius above zero")]
    NoRadius,
    #[error("a polystar has {min} to {max} sides", min = SIDES.0, max = SIDES.1)]
    Sides,
    #[error("a star's inner radius is {min} to {max} of the outer one", min = INNER.0, max = INNER.1)]
    Inner,
    #[error("a pen path needs at least two points, or three when closed")]
    TooFewPoints,
    #[error("a pen path has at most {MAX_POINTS} points")]
    TooManyPoints,
    #[error("the pen path closes back on its first point; no point can follow")]
    PointAfterClose,
    #[error("an open pen path has no area, so it needs a stroke")]
    OpenNeedsStroke,
    #[error("a pen handle belongs to a point of the path")]
    NoSuchPoint,
}

/// How a shape is painted: a fill, and an outline when there is one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub fill: Rgba8,
    pub stroke: Option<Stroke>,
}

impl Paint {
    fn apply(&self, shape: Shape) -> Shape {
        match self.stroke {
            Some(stroke) => shape.with_stroke(stroke),
            None => shape,
        }
    }
}

fn sane(values: &[f64]) -> Result<(), ShapeToolError> {
    if values.iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD) {
        Ok(())
    } else {
        Err(ShapeToolError::NotFinite)
    }
}

/// An oval filling the box at (`x`, `y`) `w` by `h`, as dragging the Oval tool makes.
pub fn oval(x: f64, y: f64, w: f64, h: f64, paint: &Paint) -> Result<Shape, ShapeToolError> {
    sane(&[x, y, w, h])?;
    if w <= 0.0 || h <= 0.0 {
        return Err(ShapeToolError::NoSize);
    }
    Shape::ellipse(
        ShapeId::new(),
        x + w / 2.0,
        y + h / 2.0,
        w / 2.0,
        h / 2.0,
        paint.fill,
    )
    .map(|shape| paint.apply(shape))
    .ok_or(ShapeToolError::NotFinite)
}

/// A regular polygon of `sides` corners, or a star of `sides` points when `inner` is the inner
/// radius as a fraction of `radius`, around `center`. The first corner points `rotation` degrees
/// clockwise from straight up, as dragging the PolyStar tool points it where the drag went.
pub fn polystar(
    center: (f64, f64),
    radius: f64,
    sides: u32,
    rotation: f64,
    inner: Option<f64>,
    paint: &Paint,
) -> Result<Shape, ShapeToolError> {
    sane(&[center.0, center.1, radius, rotation])?;
    if radius <= 0.0 {
        return Err(ShapeToolError::NoRadius);
    }
    if !(SIDES.0..=SIDES.1).contains(&sides) {
        return Err(ShapeToolError::Sides);
    }
    if let Some(ratio) = inner {
        if !ratio.is_finite() || !(INNER.0..=INNER.1).contains(&ratio) {
            return Err(ShapeToolError::Inner);
        }
    }
    Shape::polygon(
        ShapeId::new(),
        center,
        radius,
        sides,
        rotation.to_radians(),
        inner,
        paint.fill,
    )
    .map(|shape| paint.apply(shape))
    .ok_or(ShapeToolError::NotFinite)
}

/// One click of the Pen: a corner point, or a smooth one when `handle` (where the drag went) is
/// given, which shapes the curve going forward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenClick {
    pub at: (f64, f64),
    pub handle: Option<(f64, f64)>,
}

/// The path the Pen makes from `clicks`, closed or open. A closed path is filled (and outlined
/// when `paint` has a stroke); an open one has no area, so it is drawn as a line and needs the
/// stroke. A last click on the first point of a path of three or more closes it, as clicking the
/// first point does with the mouse.
pub fn pen(clicks: &[PenClick], closed: bool, paint: &Paint) -> Result<Shape, ShapeToolError> {
    if clicks.len() > MAX_POINTS {
        return Err(ShapeToolError::TooManyPoints);
    }
    let mut path = PenPath::default();
    let mut closed = closed;
    for (i, click) in clicks.iter().enumerate() {
        let handle = click.handle;
        sane(&[
            click.at.0,
            click.at.1,
            handle.map_or(0.0, |h| h.0),
            handle.map_or(0.0, |h| h.1),
        ])?;
        match path.press(Pos2::new(click.at.0 as f32, click.at.1 as f32)) {
            Press::Added => {
                if let Some((hx, hy)) = handle {
                    path.drag(Pos2::new(hx as f32, hy as f32));
                }
                path.release();
            }
            Press::Close => {
                if i + 1 != clicks.len() {
                    return Err(ShapeToolError::PointAfterClose);
                }
                closed = true;
            }
            Press::Ignored => return Err(ShapeToolError::NotFinite),
        }
    }
    path.trim_duplicates();
    let segments: Vec<PathSegment> = path.segments(closed).ok_or(ShapeToolError::TooFewPoints)?;
    let fill = if closed {
        paint.fill
    } else {
        Rgba8::TRANSPARENT
    };
    if !closed && paint.stroke.is_none() {
        return Err(ShapeToolError::OpenNeedsStroke);
    }
    let shape =
        Shape::new(ShapeId::new(), segments, fill).map_err(|_| ShapeToolError::NotFinite)?;
    Ok(paint.apply(shape))
}

/// Checks that each handle of `handles` names a click of `clicks` and attaches it.
pub fn with_handles(
    points: &[(f64, f64)],
    handles: &[(usize, (f64, f64))],
) -> Result<Vec<PenClick>, ShapeToolError> {
    let mut clicks: Vec<PenClick> = points
        .iter()
        .map(|&at| PenClick { at, handle: None })
        .collect();
    for &(index, handle) in handles {
        clicks
            .get_mut(index)
            .ok_or(ShapeToolError::NoSuchPoint)?
            .handle = Some(handle);
    }
    Ok(clicks)
}
