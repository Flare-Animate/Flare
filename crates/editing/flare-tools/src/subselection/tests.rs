#![allow(clippy::expect_used, unused_imports)]

use crate::ops::*;
use crate::test_support::*;
use emath::{Pos2, Rect};
use flare_commands::Command;
use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId, Transform2D,
};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, PathSegment, Scene, Shape, Symbol, Timeline,
    Tween,
};
use flare_history::EditorSession;
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

#[test]
fn anchors_are_the_segment_ends_and_moving_one_reshapes_the_outline() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    let span = at(&f, 0);
    let Content::Shape(shape) = find_span(f.session.document(), f.scene, span)
        .expect("span")
        .content()
    else {
        panic!("shape");
    };
    let points = anchors(shape);
    assert_eq!(points.len(), 4, "a rectangle has four corners");
    assert_eq!(points[2], (2, Pos2::new(10.0, 10.0)));
    let commands = move_anchor(
        f.session.document(),
        f.scene,
        span,
        2,
        DVec2::new(20.0, 30.0),
    )
    .expect("move");
    f.session.apply(commands).expect("apply");
    let b = bounds(&f, 0);
    assert_eq!((b.min, b.max), (Pos2::new(0.0, 0.0), Pos2::new(20.0, 30.0)));
    assert!(
        move_anchor(
            f.session.document(),
            f.scene,
            span,
            2,
            DVec2::new(20.0, 30.0)
        )
        .is_none(),
        "no movement"
    );
    assert!(
        move_anchor(f.session.document(), f.scene, span, 4, DVec2::ZERO).is_none(),
        "Close is not an anchor"
    );
    assert!(move_anchor(f.session.document(), f.scene, span, 99, DVec2::ZERO).is_none());
}

#[test]
fn moving_a_curve_anchor_carries_its_handles() {
    let mut f = fixture();
    let ellipse = Shape::ellipse(ShapeId::new(), 10.0, 10.0, 10.0, 10.0, RED).expect("ellipse");
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(ellipse)),
    );
    let span = at(&f, 0);
    let before = bounds(&f, 0);
    // The first segment is the move to the right-hand point; drag it 6 units to the right.
    let commands = move_anchor(
        f.session.document(),
        f.scene,
        span,
        0,
        DVec2::new(26.0, 10.0),
    )
    .expect("move");
    f.session.apply(commands).expect("apply");
    let after = bounds(&f, 0);
    assert!(
        after.right() > before.right() + 5.0,
        "{before:?} then {after:?}"
    );
    assert_eq!(after.left(), before.left());
}

fn point(x: f64, y: f64) -> flare_core::DocumentPoint {
    flare_core::DocumentPoint::new(x, y).expect("finite")
}

/// Two curves meeting smoothly at (30, 0).
fn two_curves(f: &mut Fixture) -> SpanRef {
    let path = vec![
        PathSegment::MoveTo(point(0.0, 0.0)),
        PathSegment::CubicTo(point(10.0, -10.0), point(20.0, -10.0), point(30.0, 0.0)),
        PathSegment::CubicTo(point(40.0, 10.0), point(50.0, 10.0), point(60.0, 0.0)),
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::opaque(200, 0, 0)).expect("shape");
    add(
        f,
        FrameSpan::new(0, NonZeroU32::new(4).expect("4"), Content::Shape(shape)),
    );
    at(f, 0)
}

fn path_of(f: &Fixture, span: SpanRef) -> Vec<PathSegment> {
    match find_element(f.session.document(), f.scene, span) {
        Some(Content::Shape(shape)) => shape.path().to_vec(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_curved_points_handles_are_shown_and_dragging_one_keeps_a_smooth_point_smooth() {
    let mut f = fixture();
    let span = two_curves(&mut f);
    let Some(Content::Shape(shape)) = find_element(f.session.document(), f.scene, span) else {
        panic!("shape");
    };
    let handles = handles_at(shape, 1);
    assert_eq!(handles.len(), 2, "one on each side of the middle point");
    assert_eq!(handles[0].grip, Grip::In);
    assert_eq!(handles[0].at, Pos2::new(20.0, -10.0));
    assert_eq!(handles[1].grip, Grip::Out);
    assert_eq!(handles[1].at, Pos2::new(40.0, 10.0));
    assert_eq!(handles_at(shape, 0).len(), 1, "the first point has one");
    let commands = move_handle(
        f.session.document(),
        f.scene,
        span,
        1,
        Grip::In,
        DVec2::new(30.0, -20.0),
        false,
    )
    .expect("moves");
    f.session.apply(commands).expect("applies");
    let path = path_of(&f, span);
    let PathSegment::CubicTo(_, c2, _) = path[1] else {
        panic!("curve");
    };
    let PathSegment::CubicTo(c1, _, _) = path[2] else {
        panic!("curve");
    };
    assert_eq!(c2.as_vec(), DVec2::new(30.0, -20.0));
    let across = c1.as_vec();
    assert!((across.x - 30.0).abs() < 1e-9, "{across:?}");
    assert!(
        (across.y - 200f64.sqrt()).abs() < 1e-9,
        "same length: {across:?}"
    );
}

#[test]
fn alt_on_a_handle_makes_a_corner_and_a_straight_line_has_no_handles() {
    let mut f = fixture();
    let span = two_curves(&mut f);
    let commands = move_handle(
        f.session.document(),
        f.scene,
        span,
        2,
        Grip::Out,
        DVec2::new(30.0, 30.0),
        true,
    )
    .expect("moves");
    f.session.apply(commands).expect("applies");
    let path = path_of(&f, span);
    let PathSegment::CubicTo(_, c2, _) = path[1] else {
        panic!("curve");
    };
    assert_eq!(c2.as_vec(), DVec2::new(20.0, -10.0), "the other stays");
    let mut g = fixture();
    add(&mut g, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    let Some(Content::Shape(rect)) = find_element(g.session.document(), g.scene, at(&g, 0)) else {
        panic!("shape");
    };
    assert!((0..5).all(|a| handles_at(rect, a).is_empty()));
}
