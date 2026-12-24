//! Modify > Shape: Expand Fill, Soften Fill Edges and Convert Lines to Fills. The selected fills
//! grow or shrink by a distance, a fill's edge is softened into bands that fade out, and a line
//! becomes a filled outline of its own. One batch, one undo step; the geometry is in `band.rs`.
//!
//! The behaviour follows AniCraft's Expand Fill, Soften Fill Edges and Convert Lines to Fills
//! (the documented behaviour; the code is Flare's own, on Flare's boolean operations).

mod band;
#[cfg(test)]
mod tests;

use flare_commands::Command;
use flare_core::{Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Gradient, GradientStop, PathSegment, Shape};
use i_overlay::core::fill_rule::FillRule;
use thiserror::Error;

use crate::common::cut::{Contour, path_of, subpaths};
use crate::common::{SpanRef, each_element, find_element, find_span, remove_element, replace_span};
use band::{area, difference, line_outline, offset};

/// The largest distance, in document units, an expand or a soften may use.
pub const MAX_DISTANCE: f64 = 1_000.0;
/// The most bands a soften may make; each is a fill, so the count stays small.
pub const MAX_STEPS: u32 = 16;

/// The operation to make on each selected shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grow {
    /// The fill grows by `distance`, or shrinks by it when `inset`.
    Expand { distance: f64, inset: bool },
    /// The fill's edge becomes `steps` bands `distance` wide, fading outwards (or inwards when
    /// `inset`); the fill keeps the core.
    Soften {
        distance: f64,
        steps: u32,
        inset: bool,
    },
    /// Each line becomes a filled outline of its width, in the line's colour.
    LinesToFills,
}

impl Grow {
    /// The name the command line and the MCP server use for the operation.
    pub fn key(self) -> &'static str {
        match self {
            Grow::Expand { .. } => "expand",
            Grow::Soften { .. } => "soften",
            Grow::LinesToFills => "lines",
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GrowError {
    #[error("the selection has no shapes to {0}; select shapes with a fill or a line")]
    NothingToDo(&'static str),
    #[error("a shape is too intricate to work out at once; do fewer at a time")]
    TooIntricate,
    #[error("the distance must be above 0 and at most {MAX_DISTANCE} document units")]
    Distance,
    #[error("the steps must be between 1 and {MAX_STEPS}")]
    Steps,
}

fn check(op: Grow) -> Result<(), GrowError> {
    match op {
        Grow::Expand { distance, .. } | Grow::Soften { distance, .. }
            if !(distance.is_finite() && distance > 0.0 && distance <= MAX_DISTANCE) =>
        {
            Err(GrowError::Distance)
        }
        Grow::Soften { steps, .. } if !(1..=MAX_STEPS).contains(&steps) => Err(GrowError::Steps),
        _ => Ok(()),
    }
}

/// The batch that makes `op` on the shapes `selected` (elements of the scene's keyframes), as one
/// undo step. A selected element the operation does not apply to is left alone; when none is
/// changed, the error says what was asked for.
pub fn grow_selection(
    document: &Document,
    scene: SceneId,
    selected: &[SpanRef],
    op: Grow,
) -> Result<Vec<Command>, GrowError> {
    check(op)?;
    let mut intricate = false;
    let commands = each_element(document, selected, |doc, at| {
        let Some(Content::Shape(shape)) = find_element(doc, scene, at) else {
            return None;
        };
        let made = match grow_shape(shape, op) {
            Ok(Some(made)) => made,
            Ok(None) => return None,
            Err(()) => {
                intricate = true;
                return None;
            }
        };
        replace_with_many(doc, scene, at, made)
    });
    match commands {
        Some(commands) => Ok(commands),
        None if intricate => Err(GrowError::TooIntricate),
        None => Err(GrowError::NothingToDo(op.key())),
    }
}

/// The shapes that replace `shape` for `op`, bottom first; an empty list removes it. `Ok(None)`
/// when the operation does not apply to it; `Err` when it is too intricate.
fn grow_shape(shape: &Shape, op: Grow) -> Result<Option<Vec<Shape>>, ()> {
    if shape.text().is_some() {
        return Ok(None);
    }
    match op {
        Grow::Expand { distance, inset } => expand(shape, distance, inset),
        Grow::Soften {
            distance,
            steps,
            inset,
        } => soften(shape, distance, steps, inset),
        Grow::LinesToFills => lines_to_fills(shape),
    }
}

/// The filled area of `shape`, or `None` when it has no fill to work on.
fn fill_area(shape: &Shape) -> Option<Vec<Contour>> {
    if shape.fill_is_invisible() {
        return None;
    }
    let contours: Vec<Contour> = subpaths(shape.path())
        .into_iter()
        .map(|(contour, _)| contour)
        .filter(|contour| contour.len() >= 3)
        .collect();
    let cleaned = area(&contours, FillRule::NonZero);
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Whether `area` holds no more than dust: nothing a fill could show.
fn covers_nothing(area: &[Contour]) -> bool {
    const DUST: f64 = 1e-6;
    area.iter().all(|c| c.len() < 3) || shoelace(area) < DUST
}

fn shoelace(area: &[Contour]) -> f64 {
    area.iter()
        .map(|c| {
            let n = c.len();
            (0..n)
                .map(|i| {
                    let (a, b) = (c[i], c[(i + 1) % n]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                / 2.0
        })
        .sum::<f64>()
        .abs()
}

/// The shape with the path `area` fills and the paint and line `shape` has. `None` when the area
/// cannot be a path.
fn with_area(shape: &Shape, area: &[Contour]) -> Option<Shape> {
    let segments = to_segments(area)?;
    let fill = shape.fill();
    Shape::new(ShapeId::new(), segments, fill)
        .ok()
        .map(|rebuilt| rebuilt.painted_like(shape))
}

fn to_segments(area: &[Contour]) -> Option<Vec<PathSegment>> {
    path_of(area, true)
}

/// A shape with no fill, only its line, which is kept when a fill is taken away.
fn line_only(shape: &Shape) -> Option<Shape> {
    let stroke = shape.stroke()?;
    let segments = shape.path().to_vec();
    let transparent = Rgba8::TRANSPARENT;
    Shape::new(ShapeId::new(), segments, transparent)
        .ok()
        .map(|line| line.with_stroke(stroke).merged(shape.is_merged()))
}

fn expand(shape: &Shape, distance: f64, inset: bool) -> Result<Option<Vec<Shape>>, ()> {
    let Some(filled) = fill_area(shape) else {
        return Ok(None);
    };
    let d = if inset { -distance } else { distance };
    let moved = offset(&filled, d).ok_or(())?;
    if covers_nothing(&moved) {
        // Nothing is left of the fill; a line it had stays where it was.
        return Ok(Some(line_only(shape).into_iter().collect()));
    }
    Ok(with_area(shape, &moved).map(|grown| vec![grown]))
}

/// The alpha of band `k` (1 is the one next to the core) of `steps`.
fn band_alpha(k: u32, steps: u32) -> f32 {
    (steps + 1).saturating_sub(k) as f32 / (steps + 1) as f32
}

fn soften(shape: &Shape, distance: f64, steps: u32, inset: bool) -> Result<Option<Vec<Shape>>, ()> {
    if shape.bitmap_fill().is_some() {
        // A picture has no alpha to fade.
        return Ok(None);
    }
    let Some(filled) = fill_area(shape) else {
        return Ok(None);
    };
    let step = distance / f64::from(steps);
    let base = if inset { -distance } else { 0.0 };
    // The offsets from the innermost edge outwards; the last is the fill itself.
    let mut levels: Vec<Vec<Contour>> = Vec::with_capacity(steps as usize + 1);
    for i in 0..=steps {
        // An inset ends exactly on the fill; an outward soften ends at the distance out.
        let level = if inset && i == steps {
            filled.clone()
        } else {
            offset(&filled, base + step * f64::from(i)).ok_or(())?
        };
        levels.push(level);
    }
    let core = levels.remove(0);
    let mut shapes: Vec<Shape> = Vec::new();
    // The outermost band first, so the faintest is lowest and the core lies on top of them all.
    for k in (1..=steps).rev() {
        let outer = &levels[k as usize - 1];
        let inner = if k == 1 {
            &core
        } else {
            &levels[k as usize - 2]
        };
        let ring = difference(outer, inner);
        if ring.is_empty() {
            continue;
        }
        let Some(faded) = faded_shape(shape, &ring, band_alpha(k, steps)) else {
            continue;
        };
        shapes.push(faded);
    }
    if core.is_empty() {
        return Ok(Some(line_only(shape).into_iter().chain(shapes).collect()));
    }
    let Some(core_shape) = with_area(shape, &core) else {
        return Err(());
    };
    shapes.push(core_shape);
    Ok(Some(shapes))
}

/// `shape`'s paint faded to `alpha`, on `area`; `None` when it cannot be a path.
fn faded_shape(shape: &Shape, area: &[Contour], alpha: f32) -> Option<Shape> {
    let segments = to_segments(area)?;
    let mut colour = shape.fill();
    colour.a = (f32::from(colour.a) * alpha).round().clamp(0.0, 255.0) as u8;
    let mut built = Shape::new(ShapeId::new(), segments, colour).ok()?;
    if let Some(gradient) = shape.gradient() {
        let stops: Vec<GradientStop> = gradient
            .stops()
            .iter()
            .map(|stop| {
                let mut c = stop.color();
                c.a = (f32::from(c.a) * alpha).round().clamp(0.0, 255.0) as u8;
                GradientStop::new(stop.offset(), c).ok()
            })
            .collect::<Option<_>>()?;
        let faded = Gradient::new(
            gradient.kind(),
            gradient.from(),
            gradient.to(),
            gradient.spread(),
            &stops,
        )
        .ok()?;
        built = built.with_gradient(faded);
    }
    Some(built.merged(shape.is_merged()))
}

fn lines_to_fills(shape: &Shape) -> Result<Option<Vec<Shape>>, ()> {
    let Some(stroke) = shape.stroke() else {
        return Ok(None);
    };
    let width = stroke.width();
    if !(width.is_finite() && width > 0.0) {
        return Ok(None);
    }
    // A stroke that varies in width is already the outline it is drawn as.
    let segments = match shape.width_outline() {
        Some(outline) => outline,
        None => {
            let loops: Vec<(Contour, bool)> = subpaths(shape.path())
                .into_iter()
                .filter(|(contour, _)| !contour.is_empty())
                .collect();
            if loops.is_empty() {
                return Ok(None);
            }
            let outline = line_outline(&loops, width).ok_or(())?;
            let cleaned = area(&outline, FillRule::NonZero);
            if cleaned.is_empty() {
                return Ok(None);
            }
            let Some(segments) = to_segments(&cleaned) else {
                return Ok(None);
            };
            segments
        }
    };
    let Ok(line) = Shape::new(ShapeId::new(), segments, stroke.color()) else {
        return Ok(None);
    };
    let line = line.merged(shape.is_merged());
    // The fill stays, without its line; the outline lies over it, where the line was.
    let mut out = Vec::new();
    if !shape.fill_is_invisible() {
        out.push(shape.clone().restroked(None));
    }
    out.push(line);
    Ok(Some(out))
}

/// The commands that give element `at` the contents `made`, bottom first, in its keyframe: the
/// first takes its place and the rest are added above it; none removes it.
fn replace_with_many(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    made: Vec<Shape>,
) -> Option<Vec<Command>> {
    if made.is_empty() {
        return remove_element(document, scene, at);
    }
    let span = find_span(document, scene, at)?;
    let mut contents = made.into_iter().map(Content::Shape);
    let first = contents.next()?;
    let mut span: FrameSpan = span.with_element(at.element, first)?;
    for content in contents {
        span = span.with_appended(content)?;
    }
    Some(replace_span(scene, at, span))
}
