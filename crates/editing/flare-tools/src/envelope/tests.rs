#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{FrameSpan, Gradient, GradientKind, Spread, Warp};
use std::num::NonZeroU32;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

fn shape_at(f: &Fixture, start: u32) -> Shape {
    match find_element(f.session.document(), f.scene, at(f, start)) {
        Some(Content::Shape(shape)) => shape.clone(),
        other => panic!("expected a shape, found {other:?}"),
    }
}

fn corners_of(shape: &Shape) -> Vec<DVec2> {
    shape
        .path()
        .iter()
        .filter_map(|s| match s {
            PathSegment::MoveTo(q) | PathSegment::LineTo(q) | PathSegment::CubicTo(_, _, q) => {
                Some(q.as_vec())
            }
            PathSegment::Close => None,
        })
        .collect()
}

/// A 100 by 60 rectangle at the origin, drawn as an object with a linear gradient.
fn gradient_rect(f: &mut Fixture) -> SpanRef {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 100.0, 60.0, RED)
        .expect("rect")
        .with_gradient(
            Gradient::new(
                GradientKind::Linear,
                p(0.0, 0.0),
                p(100.0, 0.0),
                Spread::Pad,
                &[
                    flare_document::GradientStop::new(0.0, Rgba8::opaque(255, 0, 0)).expect("stop"),
                    flare_document::GradientStop::new(1.0, Rgba8::opaque(0, 0, 255)).expect("stop"),
                ],
            )
            .expect("gradient"),
        );
    add(
        f,
        FrameSpan::new(0, NonZeroU32::new(1).expect("one"), Content::Shape(shape)),
    );
    at(f, 0)
}

fn open_on(f: &Fixture, targets: &[SpanRef], kind: Kind) -> Session {
    Session::open(f.session.document(), f.scene, targets, kind).expect("opens")
}

#[test]
fn opening_refuses_what_cannot_be_bent() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 100.0, 60.0));
    assert_eq!(
        Session::open(f.session.document(), f.scene, &[], Kind::Envelope),
        Err(BendError::NothingSelected)
    );
    add(
        &mut f,
        FrameSpan::new(5, NonZeroU32::new(1).expect("one"), Content::Empty),
    );
    assert_eq!(
        Session::open(f.session.document(), f.scene, &[at(&f, 5)], Kind::Envelope),
        Err(BendError::NotBendable)
    );
    let warped =
        shape_at(&f, 0).with_warp(Warp::empty().with_pin_added(p(10.0, 10.0)).expect("pin"));
    f.session
        .apply(replace_for_test(&f, 0, Content::Shape(warped)))
        .expect("apply");
    assert_eq!(
        Session::open(f.session.document(), f.scene, &[at(&f, 0)], Kind::Envelope),
        Err(BendError::Warped)
    );
}

/// The commands that give the element at `start` the content `content`.
fn replace_for_test(f: &Fixture, start: u32, content: Content) -> Vec<flare_commands::Command> {
    crate::common::replace_element(f.session.document(), f.scene, at(f, start), content)
        .expect("replace")
}

#[test]
fn the_rest_mesh_leaves_the_outline_where_it_is() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 20.0, 30.0, 100.0, 60.0));
    let session = open_on(&f, &[at(&f, 0)], Kind::Envelope);
    let before = corners_of(&shape_at(&f, 0));
    let bent = session
        .bend(f.session.document(), f.scene, &session.rest_mesh())
        .expect("bends");
    assert_eq!(bent.fills_kept, 0);
    run(&mut f, Some(bent.commands));
    for (a, b) in corners_of(&shape_at(&f, 0)).iter().zip(&before) {
        assert!(a.distance(*b) < 1e-6, "{a:?} vs {b:?}");
    }
}

#[test]
fn an_envelope_corner_bends_the_shape_in_one_undoable_step() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 100.0, 60.0));
    let session = open_on(&f, &[at(&f, 0)], Kind::Envelope);
    let steps = f.session.undo_labels().count();
    // Corner 15 is the bottom-right one: it goes exactly where the handle is put.
    let mesh = envelope_mesh(&session.rest_mesh(), 15, DVec2::new(120.0, 80.0)).expect("handle");
    let bent = session
        .bend(f.session.document(), f.scene, &mesh)
        .expect("bends");
    run(&mut f, Some(bent.commands));
    assert_eq!(f.session.undo_labels().count(), steps + 1, "one undo step");
    let moved = corners_of(&shape_at(&f, 0));
    assert!(
        moved
            .iter()
            .any(|q| q.distance(DVec2::new(120.0, 80.0)) < 1e-6),
        "the corner went to the handle: {moved:?}"
    );
    assert!(f.session.undo());
    assert!(
        corners_of(&shape_at(&f, 0))
            .iter()
            .any(|q| q.distance(DVec2::new(100.0, 60.0)) < 1e-6),
        "undo restores the outline"
    );
}

#[test]
fn a_distortion_with_a_parallelogram_frame_carries_the_gradient() {
    let mut f = fixture();
    let at_gradient = gradient_rect(&mut f);
    let session = open_on(&f, &[at_gradient], Kind::Distort);
    let frame = [
        DVec2::new(0.0, 0.0),
        DVec2::new(100.0, 0.0),
        DVec2::new(120.0, 60.0),
        DVec2::new(20.0, 60.0),
    ];
    let bent = session
        .bend(f.session.document(), f.scene, &distort_mesh(&frame))
        .expect("bends");
    assert_eq!(bent.fills_kept, 0, "a parallelogram carries the gradient");
    run(&mut f, Some(bent.commands));
    let moved = shape_at(&f, 0);
    let g = moved.gradient().expect("still a gradient");
    // The rest gradient runs from (0,0) to (100,0), along the frame's top side.
    assert!(
        (g.from().as_vec() - DVec2::new(0.0, 0.0)).length() < 1e-6,
        "{:?}",
        g.from()
    );
    assert!(
        (g.to().as_vec() - DVec2::new(100.0, 0.0)).length() < 1e-6,
        "{:?}",
        g.to()
    );
    let c = corners_of(&moved);
    assert!(
        c.iter().any(|q| q.distance(DVec2::new(120.0, 60.0)) < 1e-6),
        "{c:?}"
    );
}

#[test]
fn a_distortion_that_is_not_a_parallelogram_leaves_the_gradient_and_says_so() {
    let mut f = fixture();
    let at_gradient = gradient_rect(&mut f);
    let session = open_on(&f, &[at_gradient], Kind::Distort);
    let frame = [
        DVec2::new(0.0, 0.0),
        DVec2::new(100.0, 0.0),
        DVec2::new(100.0, 60.0),
        DVec2::new(10.0, 60.0),
    ];
    let bent = session
        .bend(f.session.document(), f.scene, &distort_mesh(&frame))
        .expect("bends");
    assert_eq!(bent.fills_kept, 1);
    run(&mut f, Some(bent.commands));
    let g = shape_at(&f, 0).gradient().expect("gradient");
    assert!(
        (g.to().as_vec() - DVec2::new(100.0, 0.0)).length() < 1e-6,
        "the gradient stayed"
    );
}

#[test]
fn a_shape_gone_since_the_bend_began_refuses_it() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 100.0, 60.0));
    let session = open_on(&f, &[at(&f, 0)], Kind::Envelope);
    let removed =
        crate::common::remove_element(f.session.document(), f.scene, at(&f, 0)).expect("removes");
    f.session.apply(removed).expect("apply");
    assert_eq!(
        session.bend(f.session.document(), f.scene, &session.rest_mesh()),
        Err(BendError::Gone)
    );
}

#[test]
fn handles_past_their_range_are_refused() {
    assert_eq!(
        envelope_mesh(
            &rest_mesh(&Bounds::new(DVec2::ZERO, DVec2::splat(10.0))),
            16,
            DVec2::ZERO
        ),
        Err(BendError::NoSuchHandle(16))
    );
    let frame = [
        DVec2::ZERO,
        DVec2::X * 10.0,
        DVec2::splat(10.0),
        DVec2::Y * 10.0,
    ];
    assert_eq!(
        distort_frame(&frame, 8, DVec2::ZERO, false),
        Err(BendError::NoSuchHandle(8))
    );
}

#[test]
fn a_distortion_corner_tapers_its_neighbour_and_a_side_moves_two_corners() {
    let frame = [
        DVec2::new(0.0, 0.0),
        DVec2::new(90.0, 0.0),
        DVec2::new(90.0, 60.0),
        DVec2::new(0.0, 60.0),
    ];
    let tapered = distort_frame(&frame, 0, DVec2::new(10.0, 0.0), true).expect("taper");
    assert_eq!(
        (tapered[0], tapered[1]),
        (DVec2::new(10.0, 0.0), DVec2::new(80.0, 0.0))
    );
    let side = distort_frame(&frame, 5, DVec2::new(100.0, 30.0), false).expect("side");
    assert_eq!(
        (side[1], side[2]),
        (DVec2::new(100.0, 0.0), DVec2::new(100.0, 60.0))
    );
}
