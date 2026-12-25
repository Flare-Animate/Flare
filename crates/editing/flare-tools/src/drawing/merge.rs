//! Merge Drawing, Animate's default way of drawing: shapes drawn on a layer in a keyframe become
//! one drawing that later shapes cut and join, instead of drawing objects of their own.
//!
//! What a merged shape does to the merged drawing under it, as Adobe's "Drawing modes and graphic
//! objects" describes it:
//!
//! - its fill and its line become two elements, which are picked and moved apart;
//! - its fill cuts away the part of every merged fill and line underneath that it covers;
//! - a merged fill of the same colour that it overlaps joins it, so the two are one fill;
//! - a line cuts nothing away; where it crosses, `intersections` then divides what is there.
//!
//! Drawing objects, groups, symbols and bitmaps in the keyframe are never touched, and the merged
//! drawing stays beneath them, as Animate keeps its shape under the objects on a layer. What is cut
//! or joined is made of straight pieces, as what the Eraser leaves is.

use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, Layer, MAX_ELEMENTS, Shape};
use glamx::DVec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::common::cut::{Contour, Cut, boxes_meet, cut, fill_piece, hull, hulls_meet, subpaths};

/// A keyframe's elements once merged shapes have been drawn into it.
#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    /// The merged drawing first, bottom to top, then the other elements in their order.
    pub elements: Vec<Content>,
    /// Where in `elements` the pieces of the shapes just drawn ended up, bottom first.
    pub placed: Vec<usize>,
}

/// More pieces than a keyframe may hold: stopped as soon as it is certain, so a crowded keyframe
/// or a huge batch is refused before the cutting of every shape is paid for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPieces;

/// `elements` (a keyframe's, bottom first) with `fresh` drawn above them in order. The shapes
/// marked as merged drawing ([`Shape::is_merged`]) are drawn by the rules in the module's
/// description; the others are drawing objects and join the objects above as they are, so a
/// batch that mixes the two never turns an object into merged drawing. A shape made from text is
/// a drawing object whatever it is asked to be, as Animate's text is.
pub fn merge_into(elements: Vec<Content>, fresh: Vec<Shape>) -> Result<Merged, TooManyPieces> {
    // (the piece, whether it comes from a shape drawn now)
    let mut pieces: Vec<(Shape, bool)> = Vec::new();
    let mut objects: Vec<(Content, bool)> = Vec::new();
    for element in elements {
        match element {
            Content::Empty => {}
            Content::Shape(shape) if shape.is_merged() => pieces.push((shape, false)),
            other => objects.push((other, false)),
        }
    }
    for shape in fresh {
        if pieces.len() + objects.len() > MAX_ELEMENTS {
            return Err(TooManyPieces);
        }
        if shape.text().is_some() || !shape.is_merged() {
            objects.push((Content::Shape(shape.merged(false)), true));
            continue;
        }
        let (fill, line) = split(&shape);
        if let Some(fill) = fill {
            pieces = cover(pieces, fill);
        }
        if let Some(line) = line {
            pieces.push((line, true));
        }
    }
    if pieces.len() + objects.len() > MAX_ELEMENTS {
        return Err(TooManyPieces);
    }
    let mut placed = Vec::new();
    let mut out = Vec::with_capacity(pieces.len() + objects.len());
    for (index, (content, new)) in pieces
        .into_iter()
        .map(|(shape, new)| (Content::Shape(shape), new))
        .chain(objects)
        .enumerate()
    {
        if new {
            placed.push(index);
        }
        out.push(content);
    }
    Ok(Merged {
        elements: out,
        placed,
    })
}

/// `shape`'s fill alone and its line alone, either absent when it has none. The fill keeps the
/// shape's identity, or the line does when there is no fill.
pub(super) fn split(shape: &Shape) -> (Option<Shape>, Option<Shape>) {
    if shape.fill_is_invisible() {
        return (None, shape.stroke().is_some().then(|| shape.clone()));
    }
    let line = shape.stroke().and_then(|stroke| {
        Shape::new(ShapeId::new(), shape.path().to_vec(), Rgba8::TRANSPARENT)
            .ok()
            .map(|line| line.with_stroke(stroke).merged(true))
            .map(|line| match shape.width() {
                Some(width) => line.with_width(width.clone()),
                None => line,
            })
    });
    (Some(shape.clone().restroked(None)), line)
}

/// The closed areas a shape's fill paints.
fn areas(shape: &Shape) -> Vec<Contour> {
    subpaths(shape.path())
        .into_iter()
        .map(|(contour, _)| contour)
        .filter(|contour| contour.len() >= 3)
        .collect()
}

/// Whether `piece` is a fill that `fill` joins when they overlap: a plain fill of the very same
/// solid colour. A gradient, or a piece with a line, stays a piece of its own.
fn joins(piece: &Shape, fill: &Shape) -> bool {
    piece.stroke().is_none()
        && piece.text().is_none()
        && piece.gradient().is_none()
        && fill.gradient().is_none()
        && !piece.fill_is_invisible()
        && piece.fill() == fill.fill()
}

fn overlap(a: &[Contour], b: &[Contour]) -> bool {
    boxes_meet(a, b)
        && !a
            .to_vec()
            .overlay(&b.to_vec(), OverlayRule::Intersect, FillRule::NonZero)
            .is_empty()
}

/// `pieces` with the new `fill` drawn over them: the same colour joined into it, everything else
/// cut where it covers it, and the fill itself on top.
fn cover(pieces: Vec<(Shape, bool)>, fill: Shape) -> Vec<(Shape, bool)> {
    let area = areas(&fill);
    if area.is_empty() {
        let mut pieces = pieces;
        pieces.push((fill, true));
        return pieces;
    }
    let mut joined = area.clone();
    let mut joined_reach = hull(fill.path());
    let mut absorbed = vec![false; pieces.len()];
    for (index, (piece, _)) in pieces.iter().enumerate() {
        let near = match (joined_reach, hull(piece.path())) {
            (Some(a), Some(b)) => hulls_meet(a, b),
            _ => true,
        };
        if near && joins(piece, &fill) {
            let theirs = areas(piece);
            if !boxes_meet(&theirs, &joined) {
                continue;
            }
            let union = joined.overlay(&theirs, OverlayRule::Union, FillRule::NonZero);
            // A shared edge connects two fills even though its area is zero.
            if union.len() == 1
                || !joined
                    .overlay(&theirs, OverlayRule::Intersect, FillRule::NonZero)
                    .is_empty()
            {
                joined = union.into_iter().flatten().collect();
                absorbed[index] = true;
                joined_reach = match (joined_reach, hull(piece.path())) {
                    (Some(a), Some(b)) => Some((
                        [a.0[0].min(b.0[0]), a.0[1].min(b.0[1])],
                        [a.1[0].max(b.1[0]), a.1[1].max(b.1[1])],
                    )),
                    (a, b) => a.or(b),
                };
            }
        }
    }
    // A join too big for one shape is not made: the fill cuts those pieces like any other.
    let top = if absorbed.contains(&true) {
        match fill_piece(&fill, &joined) {
            Some(whole) => whole,
            None => {
                absorbed.fill(false);
                fill.clone()
            }
        }
    } else {
        fill.clone()
    };
    let cutter: Vec<Vec<DVec2>> = area
        .iter()
        .map(|contour| contour.iter().map(|p| DVec2::new(p[0], p[1])).collect())
        .collect();
    let reach = hull(fill.path());
    let mut out = Vec::with_capacity(pieces.len() + 1);
    for ((piece, new), gone) in pieces.into_iter().zip(absorbed) {
        if gone {
            continue;
        }
        // Far from the new fill: nothing to cut, and nothing worth flattening to find out.
        if let (Some(reach), Some(there)) = (reach, hull(piece.path()))
            && !hulls_meet(reach, there)
        {
            out.push((piece, new));
            continue;
        }
        match cut(&piece, &cutter) {
            Cut::Untouched => out.push((piece, new)),
            Cut::Left(rest) => out.extend(rest.into_iter().map(|left| (left, new))),
        }
    }
    out.push((top, true));
    out
}

/// `elements` with the merged fill at `at`, just poured by the bucket, joined to every merged fill
/// of the same solid colour it overlaps, as Animate makes one drawing of a shape and the paint
/// poured inside it. Unlike a fill drawn with a tool, a poured one cuts nothing: it fills under
/// the lines around it. The joined fill takes the place of the lowest of the pieces it joined,
/// and its index comes back with the elements; with nothing to join, they come back as they were.
pub fn join_poured(elements: Vec<Content>, at: usize) -> (Vec<Content>, usize) {
    let Some(Content::Shape(poured)) = elements.get(at).cloned() else {
        return (elements, at);
    };
    if !poured.is_merged() || poured.gradient().is_some() || poured.bitmap_fill().is_some() {
        return (elements, at);
    }
    let mut joined = areas(&poured);
    let mut absorbed = Vec::new();
    for (index, element) in elements.iter().enumerate() {
        let Content::Shape(piece) = element else {
            continue;
        };
        if index == at || !piece.is_merged() || !joins(piece, &poured) {
            continue;
        }
        let theirs = areas(piece);
        if overlap(&theirs, &joined) {
            joined = joined
                .overlay(&theirs, OverlayRule::Union, FillRule::NonZero)
                .into_iter()
                .flatten()
                .collect();
            absorbed.push(index);
        }
    }
    let Some(&lowest) = absorbed.first() else {
        return (elements, at);
    };
    let Some(whole) = fill_piece(&poured, &joined) else {
        return (elements, at);
    };
    let place = lowest.min(at);
    let mut out = Vec::with_capacity(elements.len());
    let mut index = 0;
    for (i, element) in elements.into_iter().enumerate() {
        if i == place {
            index = out.len();
            out.push(Content::Shape(whole.clone()));
        } else if i != at && !absorbed.contains(&i) {
            out.push(element);
        }
    }
    (out, index)
}

/// How many of `layer`'s elements, over all its keyframes, are merged drawing rather than
/// drawing objects, as the command line and the MCP server report it.
pub fn merged_count(layer: &Layer) -> usize {
    layer
        .spans()
        .iter()
        .flat_map(|span| span.elements())
        .filter(|element| matches!(element, Content::Shape(shape) if shape.is_merged()))
        .count()
}

#[cfg(test)]
#[path = "merge_rules_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "merge_bounds_tests.rs"]
mod bounds_tests;
