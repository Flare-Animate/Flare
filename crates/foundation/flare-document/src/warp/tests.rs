#![allow(clippy::expect_used)]

use super::*;
use crate::shape::PathSegment;
use flare_core::DocumentPoint;
use glamx::{DAffine2, DVec2};

fn dp(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn pin(rest: (f64, f64), at: (f64, f64)) -> WarpPin {
    WarpPin::placed(dp(rest.0, rest.1)).moved_to(dp(at.0, at.1))
}

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn no_pins_and_pins_at_their_rests_move_nothing() {
    let points = [DVec2::new(3.0, 4.0), DVec2::new(-10.0, 7.5)];
    assert_eq!(warp_points(&[], &points), points.to_vec());
    let still = [
        pin((0.0, 0.0), (0.0, 0.0)),
        pin((50.0, 0.0), (50.0, 0.0)),
        pin((0.0, 50.0), (0.0, 50.0)),
    ];
    for v in [DVec2::new(10.0, 10.0), DVec2::new(200.0, -30.0)] {
        assert!(close(warp_point(&still, v), v));
    }
}

#[test]
fn a_pin_moves_the_point_on_it_exactly_and_its_neighbours_with_it() {
    let pins = [
        pin((0.0, 0.0), (20.0, 0.0)),
        pin((100.0, 0.0), (100.0, 0.0)),
    ];
    assert!(close(warp_point(&pins, DVec2::ZERO), DVec2::new(20.0, 0.0)));
    // A point just beside the first pin moves about as far as the pin does.
    let near = warp_point(&pins, DVec2::new(1.0, 0.0));
    assert!(
        (near.x - 21.0).abs() < 0.5 && near.y.abs() < 1e-6,
        "{near:?}"
    );
}

#[test]
fn a_rigid_turn_about_one_pin_keeps_distances() {
    // Two pins, one turned a quarter about the other: a point between them turns with them and
    // keeps its distance from the pivot.
    let pins = [pin((0.0, 0.0), (0.0, 0.0)), pin((10.0, 0.0), (0.0, 10.0))];
    let v = DVec2::new(5.0, 0.0);
    let moved = warp_point(&pins, v);
    assert!((moved.length() - 5.0).abs() < 1e-6, "{moved:?}");
}

#[test]
fn a_warp_refuses_too_many_pins_and_a_grid_out_of_range() {
    let many = vec![WarpPin::placed(dp(0.0, 0.0)); MAX_WARP_PINS + 1];
    assert_eq!(
        Warp::new(many, DEFAULT_WARP_GRID),
        Err(WarpError::TooManyPins(MAX_WARP_PINS + 1))
    );
    assert_eq!(Warp::new(Vec::new(), 3), Err(WarpError::BadGrid(3)));
    assert_eq!(Warp::new(Vec::new(), 49), Err(WarpError::BadGrid(49)));
    assert!(Warp::new(Vec::new(), MAX_WARP_GRID).is_ok());
}

#[test]
fn pin_edits_add_move_and_remove_and_refuse_a_missing_pin() {
    let warp = Warp::empty().with_pin_added(dp(1.0, 2.0)).expect("add");
    assert_eq!(warp.pins()[0].at(), dp(1.0, 2.0));
    let moved = warp.with_pin_moved(0, dp(5.0, 6.0)).expect("move");
    assert_eq!(moved.pins()[0].rest(), dp(1.0, 2.0));
    assert_eq!(moved.pins()[0].at(), dp(5.0, 6.0));
    assert_eq!(
        moved.with_pin_moved(1, dp(0.0, 0.0)),
        Err(WarpError::NoSuchPin(1))
    );
    assert_eq!(moved.with_pin_removed(3), Err(WarpError::NoSuchPin(3)));
    assert!(moved.with_pin_removed(0).expect("remove").is_empty());
    let full = (0..MAX_WARP_PINS).fold(Warp::empty(), |w, i| {
        w.with_pin_added(dp(i as f64, 0.0)).expect("room")
    });
    assert_eq!(
        full.with_pin_added(dp(0.0, 0.0)),
        Err(WarpError::TooManyPins(MAX_WARP_PINS + 1))
    );
}

#[test]
fn a_tween_moves_matching_pins_between_their_places() {
    let a = Warp::new(vec![pin((0.0, 0.0), (0.0, 0.0))], 16).expect("a");
    let b = Warp::new(vec![pin((0.0, 0.0), (10.0, 20.0))], 16).expect("b");
    let half = Warp::tween(&a, &b, 0.5);
    assert_eq!(half.pins()[0].at(), dp(5.0, 10.0));
    assert_eq!(half.pins()[0].rest(), dp(0.0, 0.0));
    assert_eq!(Warp::tween(&a, &b, 1.0).pins()[0].at(), dp(10.0, 20.0));
}

#[test]
fn a_tween_between_warps_with_different_pins_holds_the_nearer() {
    let none = Warp::empty();
    let one = Warp::empty().with_pin_added(dp(1.0, 1.0)).expect("one");
    assert!(Warp::tween(&none, &one, 0.2).is_empty());
    assert_eq!(Warp::tween(&none, &one, 0.8), one);
}

#[test]
fn mapping_moves_rest_and_at_together() {
    let warp = Warp::empty()
        .with_pin_added(dp(1.0, 0.0))
        .expect("add")
        .with_pin_moved(0, dp(2.0, 0.0))
        .expect("move");
    let mapped = warp.mapped(DAffine2::from_translation(DVec2::new(10.0, -5.0)));
    assert_eq!(mapped.pins()[0].rest(), dp(11.0, -5.0));
    assert_eq!(mapped.pins()[0].at(), dp(12.0, -5.0));
}

#[test]
fn flattening_keeps_subpaths_and_their_closing() {
    let path = [
        PathSegment::MoveTo(dp(0.0, 0.0)),
        PathSegment::LineTo(dp(10.0, 0.0)),
        PathSegment::Close,
        PathSegment::MoveTo(dp(0.0, 5.0)),
        PathSegment::CubicTo(dp(0.0, 9.0), dp(9.0, 9.0), dp(9.0, 5.0)),
    ];
    let lines = flatten(&path).expect("flatten");
    assert_eq!(lines.len(), 2);
    assert!(lines[0].closed && !lines[1].closed);
    assert_eq!(lines[0].points.len(), 2);
    assert_eq!(*lines[1].points.last().expect("end"), DVec2::new(9.0, 5.0));
    assert!(lines[1].points.len() > 2, "a curve is sampled");
}

#[test]
fn a_very_long_outline_is_refused_rather_than_drawn_slowly() {
    let mut path = vec![PathSegment::MoveTo(dp(0.0, 0.0))];
    for i in 0..(MAX_WARP_POINTS + 10) {
        path.push(PathSegment::LineTo(dp(i as f64, 1.0)));
    }
    assert!(matches!(flatten(&path), Err(WarpError::TooManyPoints(n)) if n > MAX_WARP_POINTS));
}
