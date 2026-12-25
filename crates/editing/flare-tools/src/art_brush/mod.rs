//! Art and pattern brushes: a drag lays a library symbol's artwork along its line, as Animate's
//! art and pattern brushes do. An **art** (stretched) brush bends the artwork's shapes along the
//! line, stretched from one end to the other and as thick across it as `size`; a **pattern**
//! brush places instances of the symbol along the line, one each `spacing` artwork-lengths apart,
//! turned to the line and as large as `size` is high.
//!
//! The line is the Paint Brush's centre line ([`crate::paint_brush::paint_line`]), so the two brushes
//! follow the same hand. The artwork is the shapes in the symbol's first keyframe of each layer;
//! its bounds are the bounds of their points. Geometry is in `geometry`; the batch that lays the
//! result is one undo step, as the Brush's is.
//!
//! The format of the result is ordinary: a stretched artwork is ordinary filled shapes (curves are
//! written as the straight pieces they are bent through; the artwork's strokes are not carried),
//! and a pattern is ordinary symbol instances.

mod geometry;
#[cfg(test)]
mod tests;

use flare_core::{InstanceId, ShapeId, SymbolId, Transform2D};
use flare_document::{Content, Document, Instance, PathSegment, Shape, ShapeError};
use flare_input::InputSample;
use glamx::DAffine2;
use thiserror::Error;

use crate::brush::{
    BrushStroke, LayPlan, LayRefusal, Paint, Placement, check_strokes, steady_and_guide,
};
use crate::drawing::{DrawRefusal, draw_contents, draw_shapes};
use crate::paint_brush::paint_line;
use geometry::{Centreline, Source};

/// The artwork's height across the line, in stage units, that a brush may be set to.
pub const SIZE_RANGE: std::ops::RangeInclusive<f64> = 1.0..=500.0;
/// The gap between pattern instances, in artwork lengths along the line.
pub const SPACING_RANGE: std::ops::RangeInclusive<f64> = 0.05..=10.0;
/// The most instances one pattern drag may place.
pub const MAX_STATIONS: usize = 2_000;

/// The two ways artwork lies along a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtKind {
    /// The artwork is bent along the line, from its start to its end.
    Stretched,
    /// Instances of the symbol are repeated along the line.
    Pattern,
}

impl ArtKind {
    /// The name used on the command line and in MCP (`stretch` or `pattern`).
    pub fn key(self) -> &'static str {
        match self {
            ArtKind::Stretched => "stretch",
            ArtKind::Pattern => "pattern",
        }
    }

    /// The kind a name gives; case and spaces do not matter.
    pub fn from_key(text: &str) -> Option<ArtKind> {
        match text.trim().to_ascii_lowercase().as_str() {
            "stretch" | "stretched" | "art" => Some(ArtKind::Stretched),
            "pattern" | "repeat" => Some(ArtKind::Pattern),
            _ => None,
        }
    }
}

/// An art or pattern brush: which symbol's artwork, how it lies, how large and how spaced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtBrush {
    pub kind: ArtKind,
    pub symbol: SymbolId,
    /// The artwork's height across the line, in stage units (a pattern's instances are scaled to it).
    pub size: f64,
    /// The gap between pattern instances, in artwork lengths (pattern only).
    pub spacing: f64,
}

impl ArtBrush {
    /// The settings held inside their ranges, and a finite spacing and size, or `None` when the
    /// size or spacing is not finite.
    pub fn new(kind: ArtKind, symbol: SymbolId, size: f64, spacing: f64) -> Option<ArtBrush> {
        if !size.is_finite() || !spacing.is_finite() {
            return None;
        }
        Some(ArtBrush {
            kind,
            symbol,
            size: size.clamp(*SIZE_RANGE.start(), *SIZE_RANGE.end()),
            spacing: spacing.clamp(*SPACING_RANGE.start(), *SPACING_RANGE.end()),
        })
    }
}

/// Why an art or pattern drag was not laid.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArtRefusal {
    #[error("there is no symbol to use as the brush's artwork")]
    NoSymbol,
    #[error(
        "the symbol has no shapes to draw with: an art brush needs a shape, and a pattern needs one for its size"
    )]
    NoArtwork,
    #[error("the artwork has no width or no height to lay along a line")]
    FlatArtwork,
    #[error("a pattern drag would place {0} instances; at most {MAX_STATIONS} are placed")]
    TooManyInstances(usize),
    #[error("{0}")]
    Stroke(String),
    #[error("{0}")]
    Shape(String),
    #[error("the artwork is too complex to bend along a line")]
    TooComplex,
    #[error("nothing was drawn: every stroke was a click")]
    NothingDrawn,
    #[error("{0}")]
    Draw(String),
}

/// The commands that lay `strokes` as the art brush `art` along each line: one batch and so one
/// undo step. Clicks are skipped and listed. `brush` and `paint` steady the hand and make the line
/// as the Paint Brush does; the artwork supplies its own colours.
pub fn lay_art_strokes(
    document: &Document,
    placement: Placement,
    brush: &BrushStroke,
    paint: Paint,
    strokes: &[Vec<InputSample>],
    art: &ArtBrush,
) -> Result<LayPlan, ArtRefusal> {
    check_strokes(strokes).map_err(|e: LayRefusal| ArtRefusal::Stroke(e.to_string()))?;
    let symbol = document.symbol(art.symbol).ok_or(ArtRefusal::NoSymbol)?;
    let source = Source::of(symbol.timeline().layers())?;
    let scale = art.size / source.height();
    let mut shapes: Vec<Shape> = Vec::new();
    let mut instances: Vec<Content> = Vec::new();
    let mut skipped = Vec::new();
    for (index, stroke) in strokes.iter().enumerate() {
        let samples = steady_and_guide(stroke, &paint);
        let Some(line) = paint_line(brush, &samples, paint.tolerance) else {
            skipped.push(index);
            continue;
        };
        let Some(path) = Centreline::new(&line.centre) else {
            skipped.push(index);
            continue;
        };
        match art.kind {
            ArtKind::Stretched => {
                for shape in source.stretch(&path, scale)? {
                    shapes.push(shape.merged(placement.merge));
                }
            }
            ArtKind::Pattern => {
                let placed = pattern(art.symbol, &source, &path, scale, art.spacing)?;
                if instances.len() + placed.len() > MAX_STATIONS {
                    return Err(ArtRefusal::TooManyInstances(instances.len() + placed.len()));
                }
                instances.extend(placed.into_iter().map(Content::Instance));
            }
        }
    }
    let draw = match art.kind {
        ArtKind::Stretched if !shapes.is_empty() => draw_shapes(
            document,
            placement.scene,
            placement.target,
            placement.frame,
            placement.duration,
            shapes,
            "Layer 1",
        ),
        ArtKind::Pattern if !instances.is_empty() => draw_contents(
            document,
            placement.scene,
            placement.target,
            placement.frame,
            placement.duration,
            instances,
            "Layer 1",
        ),
        _ => return Err(ArtRefusal::NothingDrawn),
    }
    .map_err(|e: DrawRefusal| ArtRefusal::Draw(format!("{e:?}")))?;
    Ok(LayPlan { draw, skipped })
}

/// The instances of `symbol` along `path`, one each `spacing` artwork-lengths apart from the start.
fn pattern(
    symbol: SymbolId,
    source: &Source,
    path: &Centreline,
    scale: f64,
    spacing: f64,
) -> Result<Vec<Instance>, ArtRefusal> {
    let step = source.width() * scale * spacing;
    if step.is_nan() || step <= 1e-9 {
        return Err(ArtRefusal::FlatArtwork);
    }
    let count = (path.length() / step).floor() as usize + 1;
    if count > MAX_STATIONS {
        return Err(ArtRefusal::TooManyInstances(count));
    }
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let (at, tangent) = path.at(k as f64 * step);
        let turn = DAffine2::from_angle(tangent.y.atan2(tangent.x));
        let matrix = DAffine2::from_translation(at)
            * turn
            * DAffine2::from_scale(glamx::DVec2::splat(scale))
            * DAffine2::from_translation(-source.centre());
        let transform = Transform2D::new(matrix).map_err(|_| ArtRefusal::FlatArtwork)?;
        out.push(Instance::new(InstanceId::new(), symbol, transform));
    }
    Ok(out)
}

/// A bent artwork shape with a new id.
pub(super) fn bent(path: Vec<PathSegment>, fill: flare_core::Rgba8) -> Result<Shape, ArtRefusal> {
    Shape::new(ShapeId::new(), path, fill).map_err(|e: ShapeError| ArtRefusal::Shape(e.to_string()))
}
