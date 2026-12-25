#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::{Rgba8, ShapeId};
use flare_document::{FrameSpan, GradientStop, Shape, Spread};
use std::num::NonZeroU32;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

fn radial() -> Gradient {
    let stops = [
        GradientStop::new(0.0, RED).expect("stop"),
        GradientStop::new(1.0, Rgba8::opaque(0, 0, 255)).expect("stop"),
    ];
    Gradient::new(
        GradientKind::Radial,
        p(50.0, 50.0),
        p(80.0, 50.0),
        Spread::Pad,
        &stops,
    )
    .expect("gradient")
}

#[test]
fn a_straight_gradient_has_its_ends_and_middle_and_a_radial_one_its_centre_and_rim() {
    let line = Gradient::linear(p(0.0, 0.0), p(100.0, 0.0), RED, RED).expect("line");
    assert_eq!(
        handle_at(&line, DVec2::new(2.0, 1.0), 5.0),
        Some(GradientHandle::Start)
    );
    assert_eq!(
        handle_at(&line, DVec2::new(50.0, 3.0), 5.0),
        Some(GradientHandle::Middle)
    );
    assert_eq!(handle_at(&line, DVec2::new(30.0, 0.0), 5.0), None);
    let round = radial();
    assert_eq!(handles(&round).len(), 2);
    assert_eq!(
        handle_at(&round, DVec2::new(79.0, 50.0), 5.0),
        Some(GradientHandle::End)
    );
}

#[test]
fn dragging_a_handle_moves_turns_or_sizes_the_gradient_and_keeps_the_rest() {
    let round = radial();
    let moved = dragged(&round, GradientHandle::Middle, DVec2::new(10.0, 5.0)).expect("moved");
    assert_eq!((moved.from(), moved.to()), (p(60.0, 55.0), p(90.0, 55.0)));
    assert_eq!(moved.kind(), GradientKind::Radial);
    assert_eq!(moved.stops(), round.stops());
    // The rim taken round a quarter turn and out: bigger and turned, the centre still.
    let turned = dragged(&round, GradientHandle::End, DVec2::new(-30.0, 40.0)).expect("turned");
    assert_eq!((turned.from(), turned.to()), (p(50.0, 50.0), p(50.0, 90.0)));
    // The rim dropped on the centre would be no gradient at all.
    assert!(dragged(&round, GradientHandle::End, DVec2::new(-30.0, 0.0)).is_none());
}

#[test]
fn the_shapes_gradient_is_replaced_as_one_step() {
    let mut f = fixture();
    let shape = Shape::rect(ShapeId::new(), 10.0, 10.0, 80.0, 80.0, RED)
        .expect("rect")
        .with_gradient(radial());
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)),
    );
    let before = gradient_at(f.session.document(), f.scene, at(&f, 0)).expect("gradient");
    let after = dragged(&before, GradientHandle::Middle, DVec2::new(5.0, 0.0)).expect("moved");
    let commands =
        set_gradient(f.session.document(), f.scene, at(&f, 0), after.clone()).expect("changes");
    f.session.apply(commands).expect("applies");
    assert_eq!(
        gradient_at(f.session.document(), f.scene, at(&f, 0)),
        Some(after.clone())
    );
    assert!(
        set_gradient(f.session.document(), f.scene, at(&f, 0), after).is_none(),
        "the same gradient changes nothing"
    );
    f.session.undo();
    assert_eq!(
        gradient_at(f.session.document(), f.scene, at(&f, 0)),
        Some(before)
    );
}
