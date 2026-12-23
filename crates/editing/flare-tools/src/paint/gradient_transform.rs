//! The Gradient Transform tool's sums: where a shape's gradient has its handles on the stage and
//! what a drag on one makes of it. A straight gradient has a handle at each end, which sets where
//! it starts, how long it is and its angle at once, and one in the middle that moves it whole; a
//! radial one has its centre, which moves it, and a handle on its rim, which sets its size and
//! turn. The stops, the kind and the spread stay as they are.

use flare_commands::Command;
use flare_core::{DocumentPoint, SceneId};
use flare_document::{Content, Document, Gradient, GradientKind};
use glamx::DVec2;

use crate::common::*;

/// A handle of a gradient on the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientHandle {
    /// A straight gradient's first end.
    Start,
    /// A straight gradient's last end, or the rim of a radial one.
    End,
    /// The middle of a straight gradient, or a radial one's centre: moves it whole.
    Middle,
}

fn point(p: DocumentPoint) -> DVec2 {
    p.as_vec()
}

/// Each handle of `gradient` and where it is, in the shape's units.
pub fn handles(gradient: &Gradient) -> Vec<(GradientHandle, DVec2)> {
    let (from, to) = (point(gradient.from()), point(gradient.to()));
    match gradient.kind() {
        GradientKind::Linear => vec![
            (GradientHandle::Start, from),
            (GradientHandle::Middle, (from + to) / 2.0),
            (GradientHandle::End, to),
        ],
        GradientKind::Radial => vec![(GradientHandle::Middle, from), (GradientHandle::End, to)],
    }
}

/// The handle within `reach` of `at`, the nearest when several are.
pub fn handle_at(gradient: &Gradient, at: DVec2, reach: f64) -> Option<GradientHandle> {
    handles(gradient)
        .into_iter()
        .map(|(handle, p)| (handle, p.distance(at)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(handle, _)| handle)
}

/// `gradient` with `handle` moved by `delta`. `None` when the ends would meet, which a gradient
/// cannot have, or a point would not be finite.
pub fn dragged(gradient: &Gradient, handle: GradientHandle, delta: DVec2) -> Option<Gradient> {
    let (mut from, mut to) = (point(gradient.from()), point(gradient.to()));
    match handle {
        GradientHandle::Start => from += delta,
        GradientHandle::End => to += delta,
        GradientHandle::Middle => {
            from += delta;
            to += delta;
        }
    }
    let from = DocumentPoint::new(from.x, from.y).ok()?;
    let to = DocumentPoint::new(to.x, to.y).ok()?;
    Gradient::new(
        gradient.kind(),
        from,
        to,
        gradient.spread(),
        gradient.stops(),
    )
    .ok()
}

/// The gradient of the shape at `at`, if it has one.
pub fn gradient_at(document: &Document, scene: SceneId, at: SpanRef) -> Option<Gradient> {
    match find_span(document, scene, at)?.element(at.element)? {
        Content::Shape(shape) => shape.gradient(),
        _ => None,
    }
}

/// Gives the shape at `at` the gradient `gradient` in place of its own. `None` when it holds no
/// shape with a gradient, or nothing would change.
pub fn set_gradient(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    gradient: Gradient,
) -> Option<Vec<Command>> {
    let Content::Shape(shape) = find_span(document, scene, at)?.element(at.element)? else {
        return None;
    };
    if shape.gradient()? == gradient {
        return None;
    }
    let changed = shape.clone().with_gradient(gradient);
    replace_element(document, scene, at, Content::Shape(changed))
}

#[cfg(test)]
#[path = "gradient_transform_tests.rs"]
mod tests;
