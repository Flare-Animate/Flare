//! A stick figure ready to animate: a head, a body and two arms and two legs, each on a layer of
//! its own, drawn as a line with a bend at the elbow or knee, as the Line tool and Object
//! Drawing make one in Animate. Every limb is its own drawing object on its own layer, so a
//! limb is turned about its shoulder or hip by itself. One validated command batch, one undo
//! step. The desktop's Insert menu, `flare stick-figure` and the MCP server's `add_stick_figure`
//! all call [`place`]. [`place_rigged`] makes the figure poseable instead: one symbol for each
//! limb, a symbol that holds them, and a rig with a bone for each limb (angle limits at the
//! shoulders, elbows, hips and knees), so Window > Rigs can pose and key it.

use std::fmt;
use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{DocumentPoint, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Cap, Content, Document, FrameSpan, Join, Layer, PathSegment, Shape, Stroke};

use crate::common::scene_timeline;

mod rigged;
#[cfg(test)]
mod rigged_tests;
#[cfg(test)]
mod tests;

pub use rigged::{RIG_PARTS, RigNames, RiggedPlaced, place_rigged};

/// The figure's parts, top layer first.
pub const PARTS: usize = 6;
/// The translation key of each part's layer name, in layer order.
pub const PART_KEYS: [&str; PARTS] = [
    "figure-part-head",
    "figure-part-body",
    "figure-part-arm-left",
    "figure-part-arm-right",
    "figure-part-leg-left",
    "figure-part-leg-right",
];
/// The layer names when nothing translates them.
pub const PART_NAMES: [&str; PARTS] = [
    "Head",
    "Body",
    "Left arm",
    "Right arm",
    "Left leg",
    "Right leg",
];
/// The smallest and largest figure, in stage units tall.
pub const HEIGHT_RANGE: (f64, f64) = (8.0, 20_000.0);
/// The widest line, in stage units.
pub const MAX_LINE: f64 = 500.0;

/// What to draw, and where. `x` is the middle of the figure and `top` the top of the head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickFigure {
    pub x: f64,
    pub top: f64,
    pub height: f64,
    pub line_width: f64,
    pub color: Rgba8,
    /// Merge Drawing instead of drawing objects, as Object Drawing off does.
    pub merged: bool,
}

/// Why the figure was not placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StickRefusal {
    NoSuchScene,
    /// A coordinate is not finite, or the height or line width is outside what can be drawn.
    BadFigure,
    /// The names given are not one for each part.
    BadNames,
    /// A layer could not be made.
    TooMany,
    /// The limbs' symbols or the rig could not be made.
    NoRig,
}

impl fmt::Display for StickRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoSuchScene => "no such scene",
            Self::BadFigure => "the stick figure's size or position is not usable",
            Self::BadNames => "a stick figure has six parts and needs six layer names",
            Self::TooMany => "the stick figure's layers cannot be made",
            Self::NoRig => "the stick figure's symbols or rig cannot be made",
        })
    }
}

impl std::error::Error for StickRefusal {}

/// The commands that place the figure, and what they make.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub commands: Vec<Command>,
    /// The part layers, in [`PART_NAMES`] order.
    pub layers: Vec<LayerId>,
}

pub(crate) fn point(x: f64, y: f64) -> Result<DocumentPoint, StickRefusal> {
    DocumentPoint::new(x, y).map_err(|_| StickRefusal::BadFigure)
}

pub(crate) fn polyline(points: &[(f64, f64)]) -> Result<Vec<PathSegment>, StickRefusal> {
    points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let at = point(*x, *y)?;
            Ok(if i == 0 {
                PathSegment::MoveTo(at)
            } else {
                PathSegment::LineTo(at)
            })
        })
        .collect()
}

/// The line every part is drawn with, once the figure's numbers are known to be usable.
pub(crate) fn stroke_of(figure: &StickFigure) -> Result<Stroke, StickRefusal> {
    let StickFigure {
        x,
        top,
        height: h,
        line_width,
        color,
        ..
    } = *figure;
    let sizes_ok = [x, top, h, line_width].iter().all(|v| v.is_finite())
        && (HEIGHT_RANGE.0..=HEIGHT_RANGE.1).contains(&h)
        && line_width > 0.0
        && line_width <= MAX_LINE;
    if !sizes_ok {
        return Err(StickRefusal::BadFigure);
    }
    Ok(Stroke::new(line_width, color)
        .map_err(|_| StickRefusal::BadFigure)?
        .with_cap(Cap::Round)
        .with_join(Join::Round))
}

/// The six shapes of `figure`, in [`PART_NAMES`] order.
pub fn shapes(figure: &StickFigure) -> Result<Vec<Shape>, StickRefusal> {
    let stroke = stroke_of(figure)?;
    let StickFigure {
        x,
        top,
        height: h,
        merged,
        ..
    } = *figure;
    let radius = 0.12 * h;
    let neck = top + 2.0 * radius;
    let shoulder = neck + 0.03 * h;
    let hip = top + 0.58 * h;
    let feet = top + h;
    let limb = |side: f64, reach: (f64, f64), end: (f64, f64), from: (f64, f64)| {
        polyline(&[
            from,
            (x + side * reach.0 * h, reach.1),
            (x + side * end.0 * h, end.1),
        ])
    };
    let paths = [
        None,
        Some(polyline(&[(x, neck), (x, hip)])?),
        Some(limb(
            -1.0,
            (0.13, shoulder + 0.12 * h),
            (0.2, shoulder + 0.26 * h),
            (x, shoulder),
        )?),
        Some(limb(
            1.0,
            (0.13, shoulder + 0.12 * h),
            (0.2, shoulder + 0.26 * h),
            (x, shoulder),
        )?),
        Some(limb(-1.0, (0.08, hip + 0.2 * h), (0.14, feet), (x, hip))?),
        Some(limb(1.0, (0.08, hip + 0.2 * h), (0.14, feet), (x, hip))?),
    ];
    let head = Shape::ellipse(
        ShapeId::new(),
        x,
        top + radius,
        radius,
        radius,
        Rgba8::TRANSPARENT,
    )
    .ok_or(StickRefusal::BadFigure)?;
    let mut out = Vec::with_capacity(PARTS);
    for path in paths {
        let shape = match path {
            None => head.clone(),
            Some(path) => Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
                .map_err(|_| StickRefusal::BadFigure)?,
        };
        out.push(shape.with_stroke(stroke).merged(merged));
    }
    Ok(out)
}

/// Places the figure on six new layers named `names` (in [`PART_NAMES`] order) at the top of
/// `scene`, each holding its part from `frame` to the end of the scene (one frame in an empty
/// one).
pub fn place(
    document: &Document,
    scene: SceneId,
    frame: u32,
    figure: &StickFigure,
    names: &[&str],
) -> Result<Placed, StickRefusal> {
    if names.len() != PARTS || names.iter().any(|n| n.trim().is_empty()) {
        return Err(StickRefusal::BadNames);
    }
    let timeline = scene_timeline(document, scene).ok_or(StickRefusal::NoSuchScene)?;
    let parts = shapes(figure)?;
    let to_end = u32::try_from(timeline.frame_count())
        .unwrap_or(u32::MAX)
        .saturating_sub(frame);
    let duration = NonZeroU32::new(to_end).unwrap_or(NonZeroU32::MIN);
    let mut commands = Vec::with_capacity(PARTS * 2);
    let mut layers = Vec::with_capacity(PARTS);
    // Each new layer goes to the bottom and is then moved to the top, so the first part ends up
    // highest: the figure reads head first from the top of the layer list.
    for (index, (shape, name)) in parts.into_iter().zip(names).enumerate() {
        let id = LayerId::new();
        let span = FrameSpan::new(frame, duration, Content::Shape(shape));
        let layer = Layer::new(id, *name, vec![span]).map_err(|_| StickRefusal::TooMany)?;
        commands.push(Command::AddLayer { scene, layer });
        commands.push(Command::MoveLayer {
            scene,
            layer: id,
            index,
        });
        layers.push(id);
    }
    Ok(Placed { commands, layers })
}
