//! The Brush's modes, as Animate's: Paint Normal lays a stroke over everything, Paint Behind
//! paints only the empty stage of the layer, under its drawing, and Paint Inside paints only
//! within the fill the stroke starts in, never over a line. Started on the empty stage, Paint
//! Inside paints as Paint Behind does, so it leaves every fill alone.
//!
//! What a stroke may not cover is taken out of it with the polygon booleans the Eraser and Merge
//! Drawing use: the fills of the layer's shapes for Paint Behind, everything but the chosen fill
//! for Paint Inside, and for both a band as wide as each line along it, so the lines still show
//! whole over the paint.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Document, Shape};
use glamx::DVec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::common::SpanRef;
use crate::common::cut::{Contour, Cut, cut, fill_piece, hull, hulls_meet, subpaths};
use crate::drawing::{DrawPlan, DrawRefusal, Target, draw_shapes, join_poured};

/// Corners of the round end drawn at each point of a line's band.
const ROUND_STEPS: usize = 8;

/// How the Brush lays its paint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BrushMode {
    /// Over everything, as a brush always paints.
    #[default]
    Normal,
    /// Only where the layer has nothing painted, under its drawing.
    Behind,
    /// Only inside the fill the stroke starts in, under the lines over it.
    Inside,
}

impl BrushMode {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Behind, Self::Inside];

    /// The short name the command line and the MCP server take.
    pub fn key(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Behind => "behind",
            Self::Inside => "inside",
        }
    }

    /// The mode called `key`, in any case.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// A keyframe's elements once strokes have been painted into them in a mode.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    pub elements: Vec<Content>,
    /// Where in `elements` the paint ended up, bottom first; empty when the mode left nothing.
    pub placed: Vec<usize>,
}

/// The commands that draw `strokes` (each shape with the point where its stroke started) into
/// `target`'s keyframe at `frame` (a new one lasting `duration`) in `mode`, by the rules every drawing follows ([`draw_shapes`]).
/// A shape marked as merged drawing stays merged where it lands on merged drawing. `Ok(None)` when
/// the mode leaves nothing of any stroke to paint, so nothing changes.
#[allow(clippy::too_many_arguments)]
pub fn draw_in_mode(
    document: &Document,
    scene: SceneId,
    target: Target,
    frame: u32,
    duration: Option<NonZeroU32>,
    strokes: Vec<(Shape, DVec2)>,
    mode: BrushMode,
    new_layer: &str,
) -> Result<Option<DrawPlan>, DrawRefusal> {
    if mode == BrushMode::Normal {
        let shapes = strokes.into_iter().map(|(shape, _)| shape).collect();
        return draw_shapes(document, scene, target, frame, duration, shapes, new_layer).map(Some);
    }
    // Placed as drawing objects first, so the layer rules decide where they go and what the
    // keyframe holds there (a held drawing copied into a new keyframe, say); then painted.
    let unmerged = strokes
        .iter()
        .map(|(s, _)| s.clone().merged(false))
        .collect();
    let mut plan = draw_shapes(
        document, scene, target, frame, duration, unmerged, new_layer,
    )?;
    let Some(Command::InsertSpan { span, .. }) = plan.commands.last_mut() else {
        return Ok(Some(plan));
    };
    let fresh: Vec<usize> = plan.placed.iter().map(|at| at.element).collect();
    let existing: Vec<Content> = span
        .elements()
        .enumerate()
        .filter(|(index, _)| !fresh.contains(index))
        .map(|(_, element)| element.clone())
        .collect();
    let painted = paint_in_mode(existing, strokes, mode);
    if painted.placed.is_empty() {
        return Ok(None);
    }
    *span = span
        .with_elements(painted.elements)
        .ok()
        .flatten()
        .ok_or(DrawRefusal::TooMany)?;
    let start = span.start();
    plan.placed = painted
        .placed
        .into_iter()
        .map(|element| SpanRef {
            layer: plan.layer,
            start,
            element,
        })
        .collect();
    Ok(Some(plan))
}

/// `elements` (a keyframe's, bottom first) with `strokes` painted into them in order, in `mode`.
/// [`BrushMode::Normal`] is Merge Drawing's or a drawing object's to place, so here it paints as
/// [`BrushMode::Behind`] does not: over everything, the strokes on top as they are.
pub fn paint_in_mode(
    elements: Vec<Content>,
    strokes: Vec<(Shape, DVec2)>,
    mode: BrushMode,
) -> Painted {
    let mut elements: Vec<Content> = elements
        .into_iter()
        .filter(|element| !matches!(element, Content::Empty))
        .collect();
    // The paint laid so far, by identity: joining fills moves elements about.
    let mut placed = Vec::new();
    for (shape, start) in strokes {
        let at = match mode {
            BrushMode::Normal => {
                elements.push(Content::Shape(shape));
                Some(elements.len() - 1)
            }
            BrushMode::Behind => behind(&mut elements, &shape),
            BrushMode::Inside => match fill_at(&elements, start) {
                Some(fill) => inside(&mut elements, &shape, fill),
                None => behind(&mut elements, &shape),
            },
        };
        if let Some(Content::Shape(laid)) = at.and_then(|at| elements.get(at)) {
            placed.push(laid.id());
        }
    }
    let mut indices: Vec<usize> = elements
        .iter()
        .enumerate()
        .filter(|(_, element)| matches!(element, Content::Shape(s) if placed.contains(&s.id())))
        .map(|(index, _)| index)
        .collect();
    indices.sort_unstable();
    Painted {
        elements,
        placed: indices,
    }
}

/// Paints `shape` where `elements` have no fill and no line, under the drawing; returns where it
/// went.
fn behind(elements: &mut Vec<Content>, shape: &Shape) -> Option<usize> {
    let mut rest = areas(shape);
    let reach = hull(shape.path());
    for element in elements.iter() {
        let Content::Shape(there) = element else {
            continue;
        };
        if !near(reach, there) {
            continue;
        }
        if !there.fill_is_invisible() && there.text().is_none() {
            rest = minus(rest, &areas(there));
        }
        rest = minus(rest, &band(there));
        if rest.is_empty() {
            return None;
        }
    }
    let piece = fill_piece(shape, &rest)?;
    if piece.is_merged() {
        // Merged drawing under everything, joined with the fills of its colour it touches.
        elements.insert(0, Content::Shape(piece));
        let (joined, at) = join_poured(std::mem::take(elements), 0);
        *elements = joined;
        Some(at)
    } else {
        // A drawing object stays above the merged drawing, as every drawing object does; it
        // covers nothing there, since every fill and line was taken out of it.
        let at = merged_run(elements);
        elements.insert(at, Content::Shape(piece));
        Some(at)
    }
}

/// Paints `shape` inside the fill of the shape at `fill`, under every line; returns where it went.
fn inside(elements: &mut Vec<Content>, shape: &Shape, fill: usize) -> Option<usize> {
    let Some(Content::Shape(target)) = elements.get(fill).cloned() else {
        return None;
    };
    let mut rest: Vec<Contour> = areas(shape)
        .overlay(&areas(&target), OverlayRule::Intersect, FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect();
    let reach = hull(shape.path());
    for element in elements.iter() {
        if rest.is_empty() {
            return None;
        }
        if let Content::Shape(there) = element
            && near(reach, there)
        {
            rest = minus(rest, &band(there));
        }
    }
    if rest.is_empty() {
        return None;
    }
    let merged = shape.is_merged() && target.is_merged();
    let piece = fill_piece(shape, &rest)?.merged(merged);
    if !merged {
        // A drawing object: just above the fill, or above the merged drawing it is part of.
        let at = if target.is_merged() {
            merged_run(elements)
        } else {
            fill + 1
        };
        elements.insert(at, Content::Shape(piece));
        return Some(at);
    }
    // Merged drawing: the paint takes the part of the fill it covers, as a merged fill does,
    // and joins the fills of its own colour it touches.
    let cutter: Vec<Vec<DVec2>> = rest
        .iter()
        .map(|contour| contour.iter().map(|p| DVec2::new(p[0], p[1])).collect())
        .collect();
    let left = match cut(&target, &cutter) {
        Cut::Untouched => vec![target],
        Cut::Left(left) => left,
    };
    let count = left.len();
    elements.splice(fill..=fill, left.into_iter().map(Content::Shape));
    let at = fill + count;
    elements.insert(at, Content::Shape(piece));
    let (joined, at) = join_poured(std::mem::take(elements), at);
    *elements = joined;
    Some(at)
}

/// The topmost shape whose fill `point` is in: the fill Paint Inside paints.
fn fill_at(elements: &[Content], point: DVec2) -> Option<usize> {
    elements
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, element)| {
            let Content::Shape(shape) = element else {
                return None;
            };
            (!shape.fill_is_invisible()
                && shape.text().is_none()
                && winding(&areas(shape), point) != 0)
                .then_some(index)
        })
}

/// How many times `contours` wind round `point`; 0 is outside.
fn winding(contours: &[Contour], point: DVec2) -> i32 {
    let mut turns = 0;
    for contour in contours {
        for (i, a) in contour.iter().enumerate() {
            let b = contour[(i + 1) % contour.len()];
            let side = (b[0] - a[0]) * (point.y - a[1]) - (point.x - a[0]) * (b[1] - a[1]);
            if a[1] <= point.y {
                if b[1] > point.y && side > 0.0 {
                    turns += 1;
                }
            } else if b[1] <= point.y && side < 0.0 {
                turns -= 1;
            }
        }
    }
    turns
}

/// How many elements at the bottom are merged drawing.
fn merged_run(elements: &[Content]) -> usize {
    elements
        .iter()
        .take_while(|element| matches!(element, Content::Shape(s) if s.is_merged()))
        .count()
}

/// Whether `there` may touch what reaches over `reach`.
fn near(reach: Option<([f64; 2], [f64; 2])>, there: &Shape) -> bool {
    match (reach, hull(there.path())) {
        (Some(a), Some(b)) => {
            // A line reaches past its points by half its width.
            let pad = there.stroke().map_or(0.0, |s| s.width() / 2.0);
            let b = ([b.0[0] - pad, b.0[1] - pad], [b.1[0] + pad, b.1[1] + pad]);
            hulls_meet(a, b)
        }
        _ => true,
    }
}

/// The closed areas a shape's fill paints.
fn areas(shape: &Shape) -> Vec<Contour> {
    subpaths(shape.path())
        .into_iter()
        .map(|(contour, _)| contour)
        .filter(|contour| contour.len() >= 3)
        .collect()
}

fn minus(rest: Vec<Contour>, taken: &[Contour]) -> Vec<Contour> {
    if taken.is_empty() || rest.is_empty() {
        return rest;
    }
    rest.overlay(&taken.to_vec(), OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect()
}

/// The area `shape`'s line covers, as many small pieces all turning the same way (so together
/// they are one area under the non-zero rule): a strip along each straight piece and a round end
/// at each point. Empty for a shape with no line.
fn band(shape: &Shape) -> Vec<Contour> {
    let Some(stroke) = shape.stroke() else {
        return Vec::new();
    };
    if shape.text().is_some() {
        return Vec::new();
    }
    // A hairline still covers a unit, as it is drawn.
    let half = (stroke.width() / 2.0).max(0.5);
    let mut out = Vec::new();
    for (mut contour, closed) in subpaths(shape.path()) {
        if closed && contour.first() != contour.last() {
            contour.extend(contour.first().copied());
        }
        for pair in contour.windows(2) {
            let (a, b) = (DVec2::from(pair[0]), DVec2::from(pair[1]));
            let along = b - a;
            if along.length_squared() > f64::EPSILON {
                let side = along.perp().normalize() * half;
                out.push(counterclockwise(vec![
                    a - side,
                    b - side,
                    b + side,
                    a + side,
                ]));
            }
        }
        for p in &contour {
            let at = DVec2::from(*p);
            let round = (0..ROUND_STEPS)
                .map(|i| {
                    let turn = std::f64::consts::TAU * i as f64 / ROUND_STEPS as f64;
                    at + DVec2::new(turn.cos(), turn.sin()) * half
                })
                .collect();
            out.push(counterclockwise(round));
        }
    }
    out
}

/// `points` as a contour turning counterclockwise (with y up), whichever way they ran.
fn counterclockwise(mut points: Vec<DVec2>) -> Contour {
    let twice_area: f64 = (0..points.len())
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    if twice_area < 0.0 {
        points.reverse();
    }
    points.into_iter().map(|p| [p.x, p.y]).collect()
}
