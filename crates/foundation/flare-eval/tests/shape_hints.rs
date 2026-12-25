//! Shape hints in a shape tween: a hint placed on both outlines pins its point on the start
//! outline to its point on the end outline, and anything not placed changes nothing.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, Scene, Shape, ShapeHint, Timeline, Tween,
};
use flare_eval::{evaluate_frame, morph, morph_hinted, nearest_outline_point};
use glamx::DVec2;

const BLACK: Rgba8 = Rgba8::opaque(0, 0, 0);

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

/// A closed square with corners at `(x, y)` and `(x + side, y + side)`.
fn square(x: f64, y: f64, side: f64) -> Shape {
    let path = vec![
        PathSegment::MoveTo(pt(x, y)),
        PathSegment::LineTo(pt(x + side, y)),
        PathSegment::LineTo(pt(x + side, y + side)),
        PathSegment::LineTo(pt(x, y + side)),
        PathSegment::Close,
    ];
    Shape::new(ShapeId::new(), path, BLACK).expect("square")
}

fn first_point(shape: &Shape) -> DVec2 {
    match shape.path().first() {
        Some(PathSegment::MoveTo(p)) => p.as_vec(),
        other => panic!("a shape starts with a move, not {other:?}"),
    }
}

fn hint(start: (f64, f64), end: (f64, f64)) -> ShapeHint {
    ShapeHint::new(pt(start.0, start.1), pt(end.0, end.1))
}

#[test]
fn the_nearest_outline_point_is_on_the_edge() {
    let (on, distance) =
        nearest_outline_point(&square(0.0, 0.0, 10.0), DVec2::new(5.0, -3.0)).expect("an outline");
    assert!(
        (on - DVec2::new(5.0, 0.0)).length() < 1e-6,
        "on the bottom edge: {on:?}"
    );
    assert!(
        (distance - 3.0).abs() < 1e-6,
        "three units away: {distance}"
    );
}

#[test]
fn no_hints_is_exactly_the_plain_morph() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let plain = morph(&a, &b, 0.37).expect("a morph");
    let hinted = morph_hinted(&a, &b, &[], 0.37).expect("a morph");
    assert_eq!(plain.path(), hinted.path());
}

#[test]
fn a_placed_hint_pins_its_points_together() {
    // The right edge of the first square to the top edge of the second: the in-between starts
    // halfway between the two, where the contour begins.
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let hints = [hint((10.0, 5.0), (55.0, 10.0))];
    let halfway = morph_hinted(&a, &b, &hints, 0.5).expect("a morph");
    let want = DVec2::new(32.5, 7.5);
    assert!(
        (first_point(&halfway) - want).length() < 1e-6,
        "{:?}",
        first_point(&halfway)
    );
    let start = morph_hinted(&a, &b, &hints, 0.0).expect("a morph");
    let end = morph_hinted(&a, &b, &hints, 1.0).expect("a morph");
    assert!((first_point(&start) - DVec2::new(10.0, 5.0)).length() < 1e-6);
    assert!((first_point(&end) - DVec2::new(55.0, 10.0)).length() < 1e-6);
}

#[test]
fn a_hint_not_on_an_outline_changes_nothing() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let plain = morph(&a, &b, 0.5).expect("a morph");
    // The centre of the first square is nowhere near its outline.
    let unplaced = morph_hinted(&a, &b, &[hint((5.0, 5.0), (55.0, 10.0))], 0.5).expect("a morph");
    assert_eq!(plain.path(), unplaced.path());
}

#[test]
fn a_hint_placed_on_one_shape_only_changes_nothing() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let plain = morph(&a, &b, 0.5).expect("a morph");
    // Placed on the start square, but its end sits in the middle of the end square.
    let half = morph_hinted(&a, &b, &[hint((10.0, 5.0), (55.0, 5.0))], 0.5).expect("a morph");
    assert_eq!(plain.path(), half.path());
}

#[test]
fn crossing_hints_never_break_the_morph() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let crossed = [
        hint((10.0, 5.0), (60.0, 5.0)),
        hint((5.0, 0.0), (50.0, 5.0)),
        hint((0.0, 5.0), (55.0, 0.0)),
    ];
    for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let shape = morph_hinted(&a, &b, &crossed, t).expect("a morph");
        assert!(shape.path().len() >= 5, "a closed outline at t={t}");
    }
}

#[test]
fn a_hinted_tween_draws_the_hinted_in_between() {
    let hints = vec![hint((10.0, 5.0), (55.0, 10.0))];
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![
            FrameSpan::new(
                0,
                NonZeroU32::new(4).expect("nz"),
                Content::Shape(square(0.0, 0.0, 10.0)),
            )
            .with_tween(Tween::Shape)
            .with_hints(hints)
            .expect("hints on a shape tween"),
            FrameSpan::new(4, NonZeroU32::MIN, Content::Shape(square(50.0, 0.0, 10.0))),
        ],
    )
    .expect("layer");
    let scene = SceneId::new();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document");
    let frame = evaluate_frame(&document, scene, 2).expect("frame");
    let drawn = frame.shapes.first().expect("a shape");
    // Halfway through a tween of four frames: frame 2 is half way by the even ease.
    assert!((first_point(&drawn.shape) - DVec2::new(32.5, 7.5)).length() < 1e-6);
}

#[test]
fn every_placed_hint_meets_its_partner_in_the_in_between() {
    // Three hints, in the same order round both squares: each pair's midpoint lies on the
    // in-between's outline, so the points really do travel together.
    let (a, b) = (square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0));
    let pairs = [
        ((10.0, 5.0), (60.0, 5.0)),
        ((5.0, 10.0), (55.0, 10.0)),
        ((0.0, 5.0), (50.0, 5.0)),
    ];
    let hints: Vec<ShapeHint> = pairs.iter().map(|&(p, q)| hint(p, q)).collect();
    let middle = morph_hinted(&a, &b, &hints, 0.5).expect("a morph");
    for ((p, q), _) in pairs.iter().zip(&hints) {
        let mid = DVec2::new((p.0 + q.0) * 0.5, (p.1 + q.1) * 0.5);
        let (_, distance) = nearest_outline_point(&middle, mid).expect("an outline");
        assert!(
            distance < 1e-6,
            "the midpoint {mid:?} is {distance} from the in-between's outline"
        );
    }
}
