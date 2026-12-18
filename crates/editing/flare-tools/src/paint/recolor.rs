//! The current colors given to what is selected, as Animate does when a color is picked with a
//! drawing selected: the fill and the line of each selected shape take the colors that changed.

use flare_commands::Command;
use flare_core::{Rgba8, SceneId};
use flare_document::{Content, Document, Gradient, GradientKind, GradientStop, Shape, Spread};

use super::{Fill, gradient_over};
use crate::common::*;

/// The shape at `at` with `fill` for its fill and `stroke` for its line's color, each when given.
/// A gradient stays where the shape's own gradient lies when that is of the same kind, so a color
/// changed after the gradient was placed does not undo the placing; a shape with no line keeps
/// none. `None` when `at` holds no shape or nothing would change.
pub fn recolor(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    fill: Option<&Fill>,
    stroke: Option<Rgba8>,
) -> Option<Vec<Command>> {
    let Some(Content::Shape(shape)) = find_element(document, scene, at) else {
        return None;
    };
    let mut painted = match fill {
        Some(fill) => filled(shape, fill),
        None => shape.clone(),
    };
    if let Some(color) = stroke
        && let Some(line) = painted.stroke()
    {
        painted = painted.restroked(Some(line.with_color(color)));
    }
    if painted == *shape {
        return None;
    }
    replace_element(document, scene, at, Content::Shape(painted))
}

fn filled(shape: &Shape, fill: &Fill) -> Shape {
    let (kind, spread, stops, vertical) = match fill {
        Fill::Solid(color) => return shape.clone().with_fill(*color),
        Fill::Linear {
            start,
            end,
            vertical,
        } => {
            let stops = [(0.0, *start), (1.0, *end)]
                .into_iter()
                .filter_map(|(offset, color)| GradientStop::new(offset, color).ok())
                .collect::<Vec<_>>();
            (GradientKind::Linear, Spread::Pad, stops, *vertical)
        }
        Fill::Stops {
            kind,
            spread,
            stops,
            vertical,
        } => (*kind, *spread, stops.clone(), *vertical),
    };
    let Some(first) = stops.first().map(GradientStop::color) else {
        return shape.clone();
    };
    let kept = shape
        .gradient()
        .filter(|g| g.kind() == kind)
        .and_then(|g| Gradient::new(kind, g.from(), g.to(), spread, &stops).ok());
    match kept.or_else(|| gradient_over(shape, kind, spread, &stops, vertical)) {
        Some(gradient) => shape.clone().with_fill(first).with_gradient(gradient),
        None => shape.clone().with_fill(first),
    }
}

#[cfg(test)]
#[path = "recolor_tests.rs"]
mod tests;
