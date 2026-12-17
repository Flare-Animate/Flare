//! The Faucet: a click deletes what it hits whole, as Animate's Faucet does. A shape with both a
//! fill and a line loses only the part the click touched, so a click on the outline takes the
//! line and a click inside takes the fill, and the other part stays where it was.

use flare_commands::Command;
use flare_core::{LayerId, SceneId, ShapeId};
use flare_document::{Content, Document, Shape};
use glamx::DVec2;

use super::mode::split;
use super::{
    Cut, MAX_ERASER_SIZE, TipShape, cut, delete_on_frame, frame, rework, spared, tip_outlines,
};
use crate::common::{SpanRef, find_span};

/// The width of the tip a Faucet click uses to find the shape under it.
const FAUCET_PROBE: f64 = 2.0;

/// The commands a Faucet click at `point` makes on every shape it touches at `frame`, on the
/// layers the Eraser reaches, as one undo step. Shapes the Eraser spares stay, and a click that
/// touches nothing makes no commands.
pub fn faucet(
    document: &Document,
    scene: SceneId,
    frame: u32,
    point: DVec2,
    only: Option<LayerId>,
    selected: &[ShapeId],
) -> Vec<Command> {
    let probe = probe(point);
    rework(document, scene, frame, only, selected, |_, _, shape| {
        faucet_cut(shape, &probe)
    })
}

/// [`faucet`] for the one element `at` names, on `frame` alone, as the desktop Faucet does. A
/// shape the click touches loses only the part touched, and a click that touches nothing changes
/// nothing. Empty when the element is not there, is not a shape the click touches, or is spared
/// by `selected`; a non-shape element goes whole, as [`delete_on_frame`](super::delete_on_frame)
/// takes it.
pub fn faucet_part(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    frame: u32,
    point: DVec2,
    selected: &[ShapeId],
) -> Vec<Command> {
    let Some(span) = find_span(document, scene, at) else {
        return Vec::new();
    };
    let Some(content) = span.element(at.element) else {
        return Vec::new();
    };
    let Content::Shape(shape) = content else {
        return delete_on_frame(document, scene, at, frame);
    };
    if spared(shape, selected) {
        return Vec::new();
    }
    let replacement = match faucet_cut(shape, &probe(point)) {
        Cut::Untouched => return Vec::new(),
        Cut::Left(pieces) => pieces,
    };
    let mut kept: Vec<Content> = Vec::with_capacity(span.element_count());
    for (index, content) in span.elements().enumerate() {
        if index == at.element {
            kept.extend(replacement.iter().cloned().map(Content::Shape));
        } else {
            kept.push(content.clone());
        }
    }
    frame::keep_on_frame(scene, at.layer, span, frame, kept)
}

/// What a Faucet click at the probe does to `shape`: the line when the probe touches it, else the
/// fill when the probe touches that, else (a shape with one part) the whole shape when touched.
pub(super) fn faucet_cut(shape: &Shape, probe: &[Vec<DVec2>]) -> Cut {
    let Some((fill, line)) = split(shape) else {
        return match cut(shape, probe) {
            Cut::Untouched => Cut::Untouched,
            Cut::Left(_) => Cut::Left(Vec::new()),
        };
    };
    if touches(&line, probe) {
        Cut::Left(vec![fill])
    } else if touches(&fill, probe) {
        Cut::Left(vec![line])
    } else {
        Cut::Untouched
    }
}

fn touches(shape: &Shape, probe: &[Vec<DVec2>]) -> bool {
    matches!(cut(shape, probe), Cut::Left(_))
}

/// The area a Faucet click covers: a round probe [`FAUCET_PROBE`] across at `point`.
fn probe(point: DVec2) -> Vec<Vec<DVec2>> {
    let Some(at) = flare_input::InputSample::mouse(point.x, point.y) else {
        return Vec::new();
    };
    tip_outlines(
        TipShape::Round,
        &[at],
        FAUCET_PROBE.min(MAX_ERASER_SIZE),
        false,
    )
}
