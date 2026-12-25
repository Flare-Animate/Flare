//! Joining pieces of drawing back into one, as Animate's Modify > Combine Objects > Union does:
//! the selected fills of one colour become one fill, and the selected lines of one style one line,
//! so a drawing cut by a selection, or drawn in parts, is picked and moved as one again.

use flare_commands::Command;
use flare_core::{Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, Shape, Stroke};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::common::cut::{Contour, fill_piece, subpaths};
use crate::common::{SpanRef, replace_span, scene_timeline};

/// What a shape is joined by: its fill (and line, for a drawing object that has both), or its
/// line alone. Text, gradients and pictures are left as they are.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fill(Rgba8, Option<Stroke>),
    Line(Stroke),
}

fn kind_of(shape: &Shape) -> Option<Kind> {
    if shape.text().is_some() || shape.gradient().is_some() || shape.bitmap_fill().is_some() {
        return None;
    }
    if shape.fill_is_invisible() {
        return shape.stroke().map(Kind::Line);
    }
    Some(Kind::Fill(shape.fill(), shape.stroke()))
}

/// The shapes of one kind joined into one: fills into the area they cover together, lines into
/// one line of all their strokes. `None` when the result cannot be made.
fn joined(kind: Kind, shapes: &[&Shape]) -> Option<Shape> {
    let first = *shapes.first()?;
    match kind {
        Kind::Fill(_, stroke) => {
            let mut area: Vec<Contour> = Vec::new();
            for shape in shapes {
                let theirs: Vec<Contour> = subpaths(shape.path())
                    .into_iter()
                    .map(|(contour, _)| contour)
                    .filter(|contour| contour.len() >= 3)
                    .collect();
                area = if area.is_empty() {
                    theirs
                } else {
                    area.overlay(&theirs, OverlayRule::Union, FillRule::NonZero)
                        .into_iter()
                        .flatten()
                        .collect()
                };
            }
            let piece = fill_piece(first, &area)?;
            Some(match stroke {
                Some(stroke) => piece.with_stroke(stroke),
                None => piece,
            })
        }
        Kind::Line(stroke) => {
            let path = shapes
                .iter()
                .flat_map(|s| s.path().iter().copied())
                .collect();
            Some(
                Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
                    .ok()?
                    .with_stroke(stroke)
                    .merged(first.is_merged()),
            )
        }
    }
}

/// The commands that join the selected shapes (`selected`) of each keyframe they are in, as one
/// undo step, and what to select afterwards: per keyframe, the fills of each colour become one
/// fill where the lowest of them was, and the lines of each style one line. `None` when there are
/// no two shapes of one kind in one keyframe to join.
pub fn join_shapes(
    document: &Document,
    scene: SceneId,
    selected: &[SpanRef],
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    let timeline = scene_timeline(document, scene)?;
    let mut keyframes: Vec<(flare_core::LayerId, u32)> = Vec::new();
    for at in selected {
        if !keyframes.contains(&(at.layer, at.start)) {
            keyframes.push((at.layer, at.start));
        }
    }
    let mut commands = Vec::new();
    let mut picked = Vec::new();
    for (layer, start) in keyframes {
        let Some(span) = timeline
            .layers()
            .iter()
            .find(|l| l.id() == layer)
            .and_then(|l| l.spans().iter().find(|s| s.start() == start))
        else {
            continue;
        };
        let elements: Vec<&Content> = span.elements().collect();
        let chosen: Vec<usize> = selected
            .iter()
            .filter(|at| at.layer == layer && at.start == start)
            .map(|at| at.element)
            .collect();
        // Each kind's selected shapes, in drawing order.
        let mut groups: Vec<(Kind, Vec<usize>)> = Vec::new();
        for (index, element) in elements.iter().enumerate() {
            let Content::Shape(shape) = element else {
                continue;
            };
            if !chosen.contains(&index) {
                continue;
            }
            let Some(kind) = kind_of(shape) else {
                continue;
            };
            match groups.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, members)) => members.push(index),
                None => groups.push((kind, vec![index])),
            }
        }
        // Where each joined shape goes (the lowest member's place) and which members go away.
        let mut replace: Vec<(usize, Shape)> = Vec::new();
        let mut gone: Vec<usize> = Vec::new();
        for (kind, members) in groups.iter().filter(|(_, m)| m.len() > 1) {
            let shapes: Vec<&Shape> = members
                .iter()
                .filter_map(|&i| match elements[i] {
                    Content::Shape(shape) => Some(shape),
                    _ => None,
                })
                .collect();
            let Some(whole) = joined(*kind, &shapes) else {
                continue;
            };
            replace.push((members[0], whole));
            gone.extend(members[1..].iter().copied());
        }
        if replace.is_empty() {
            continue;
        }
        let mut out = Vec::with_capacity(elements.len());
        let mut select = Vec::new();
        for (index, element) in elements.iter().enumerate() {
            if gone.contains(&index) {
                continue;
            }
            if chosen.contains(&index) {
                select.push(out.len());
            }
            match replace.iter().find(|(at, _)| *at == index) {
                Some((_, whole)) => out.push(Content::Shape(whole.clone())),
                None => out.push((*element).clone()),
            }
        }
        let Ok(Some(new_span)) = span.with_elements(out) else {
            continue;
        };
        let at = SpanRef {
            layer,
            start,
            element: 0,
        };
        commands.extend(replace_span(scene, at, new_span));
        picked.extend(select.into_iter().map(|element| SpanRef { element, ..at }));
    }
    (!commands.is_empty()).then_some((commands, picked))
}
