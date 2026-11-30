//! How a drawn line is shaped, as Animate names it: a straight line (the Line tool, or the
//! Pencil set to Straighten), a smoothed curve (the Pencil's Smooth), a line kept as drawn (the
//! Pencil's Ink) or a filled brush stroke. One list of them for the pointer badge, the options
//! panel, the status bar, the command line and the MCP server, so every surface says the same.

use emath::Pos2;
use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{PathSegment, Shape, Stroke};

use crate::pencil::{simplify, smooth_path};

#[cfg(test)]
mod tests;

/// The most points one drawn line may be given; a longer drag is refused, not cut.
pub const MAX_POINTS: usize = 100_000;

/// What a line looks like once it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StrokeStyle {
    /// Straight segments: the Line tool, or the Pencil's Straighten.
    Straight,
    /// A smoothed curve: the Pencil's Smooth.
    Smooth,
    /// The line as drawn, lightly cleaned: the Pencil's Ink.
    Ink,
    /// A filled outline whose width follows the pen: the Brush.
    Brush,
}

impl StrokeStyle {
    pub const ALL: [Self; 4] = [Self::Straight, Self::Smooth, Self::Ink, Self::Brush];

    /// The name the command line and the MCP server use.
    pub fn name(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Smooth => "smooth",
            Self::Ink => "ink",
            Self::Brush => "brush",
        }
    }

    /// The icon in `assets/ui/icons` that shows it.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Straight => "stroke-straight",
            Self::Smooth => "stroke-smooth",
            Self::Ink => "stroke-ink",
            Self::Brush => "stroke-brush",
        }
    }

    /// The translation key of its label.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Straight => "line-style-straight",
            Self::Smooth => "line-style-smooth",
            Self::Ink => "line-style-ink",
            Self::Brush => "line-style-brush",
        }
    }
}

/// The Pencil's three modes in Animate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PencilMode {
    /// Rough strokes become straight segments.
    Straighten,
    /// Rough strokes become smooth curves.
    #[default]
    Smooth,
    /// The stroke stays nearly as drawn.
    Ink,
}

impl PencilMode {
    pub const ALL: [Self; 3] = [Self::Straighten, Self::Smooth, Self::Ink];

    pub fn name(self) -> &'static str {
        match self {
            Self::Straighten => "straighten",
            Self::Smooth => "smooth",
            Self::Ink => "ink",
        }
    }

    /// The mode a name (as [`PencilMode::name`] gives, any case) says.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.name().eq_ignore_ascii_case(name.trim()))
    }

    /// How a line drawn in this mode looks.
    pub fn style(self) -> StrokeStyle {
        match self {
            Self::Straighten => StrokeStyle::Straight,
            Self::Smooth => StrokeStyle::Smooth,
            Self::Ink => StrokeStyle::Ink,
        }
    }
}

/// How much more of the wobble Straighten takes out than Smooth does, and how little Ink does.
const STRAIGHTEN_TOLERANCE: f32 = 3.0;
const INK_TOLERANCE: f32 = 0.25;

/// The path the Pencil keeps for a drag through `points` in `mode`, `tolerance` being how far
/// the kept line may stray from the drag. `None` for fewer than two points or a coordinate that
/// is not finite.
pub fn pencil_path(mode: PencilMode, points: &[Pos2], tolerance: f32) -> Option<Vec<PathSegment>> {
    if points.len() < 2 || points.len() > MAX_POINTS || points.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let tolerance = tolerance.max(0.0);
    match mode {
        PencilMode::Smooth => smooth_path(&simplify(points, tolerance)),
        PencilMode::Straighten => polyline(&simplify(points, tolerance * STRAIGHTEN_TOLERANCE)),
        PencilMode::Ink => polyline(&simplify(points, tolerance * INK_TOLERANCE)),
    }
}

/// The points a live preview draws for a drag in `mode`: the line [`pencil_path`] will keep,
/// flattened to straight pieces.
pub fn pencil_preview(mode: PencilMode, points: &[Pos2], tolerance: f32) -> Vec<Pos2> {
    let tolerance = tolerance.max(0.0);
    match mode {
        PencilMode::Smooth => crate::pencil::smoothed_points(points, tolerance),
        PencilMode::Straighten => simplify(points, tolerance * STRAIGHTEN_TOLERANCE),
        PencilMode::Ink => simplify(points, tolerance * INK_TOLERANCE),
    }
}

/// Straight segments through `points`.
pub fn polyline(points: &[Pos2]) -> Option<Vec<PathSegment>> {
    if points.len() < 2 {
        return None;
    }
    let mut path = Vec::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        let at = DocumentPoint::new(f64::from(p.x), f64::from(p.y)).ok()?;
        path.push(if i == 0 {
            PathSegment::MoveTo(at)
        } else {
            PathSegment::LineTo(at)
        });
    }
    Some(path)
}

/// An open, unfilled line shape through `points` in the pencil `mode`, stroked as `stroke`.
/// `None` for a click (fewer than two distinct points) or a bad coordinate. It is a drawing
/// object, as the tools make it; `merged` says whether it is merged drawing instead.
pub fn pencil_shape(
    mode: PencilMode,
    points: &[Pos2],
    tolerance: f32,
    stroke: Stroke,
    merged: bool,
) -> Option<Shape> {
    let path = pencil_path(mode, points, tolerance)?;
    Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .ok()
        .map(|shape| shape.with_stroke(stroke).merged(merged))
}

/// A straight line from `from` to `to`, held to the nearest of eight directions when
/// `constrain` (Shift in the Line tool). `None` when it has no length or a bad coordinate.
pub fn line_shape(
    from: Pos2,
    to: Pos2,
    constrain: bool,
    stroke: Stroke,
    merged: bool,
) -> Option<Shape> {
    let to = if constrain {
        crate::line::constrain(from, to)
    } else {
        to
    };
    if !from.is_finite() || !to.is_finite() || from == to {
        return None;
    }
    let path = polyline(&[from, to])?;
    Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .ok()
        .map(|shape| shape.with_stroke(stroke).merged(merged))
}
