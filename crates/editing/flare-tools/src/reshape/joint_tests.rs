//! Moving the ends and corners of merged drawing, and lines joined there.
#![allow(clippy::expect_used)]

use super::*;
use crate::common::find_span;
use crate::test_support::*;
use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{Content, FrameSpan, PathSegment, Shape, Stroke};
use std::num::NonZeroU32;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

fn polyline(points: &[(f64, f64)], merged: bool) -> Shape {
    let path = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            if i == 0 {
                PathSegment::MoveTo(p(x, y))
            } else {
                PathSegment::LineTo(p(x, y))
            }
        })
        .collect();
    Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .expect("shape")
        .with_stroke(Stroke::new(2.0, Rgba8::opaque(0, 0, 0)).expect("stroke"))
        .merged(merged)
}

/// A keyframe at frame 0 holding `shapes`, bottom first.
fn with_shapes(shapes: Vec<Shape>) -> Fixture {
    let mut f = fixture();
    let first = FrameSpan::new(0, NonZeroU32::MIN, Content::Empty);
    let span = first
        .with_elements(shapes.into_iter().map(Content::Shape).collect())
        .expect("valid")
        .expect("not empty");
    add(&mut f, span);
    f
}

fn shapes(f: &Fixture) -> Vec<Shape> {
    find_span(f.session.document(), f.scene, at(f, 0))
        .expect("span")
        .elements()
        .filter_map(|c| match c {
            Content::Shape(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

fn ends(shape: &Shape) -> Vec<DVec2> {
    shape
        .path()
        .iter()
        .filter_map(|s| match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                Some(p.as_vec())
            }
            PathSegment::Close => None,
        })
        .collect()
}

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

#[test]
fn dragging_where_two_lines_meet_moves_both_ends_and_leaves_their_other_ends() {
    // A body and an arm that starts where the body ends, as a stick figure is drawn.
    let mut f = with_shapes(vec![
        polyline(&[(100.0, 0.0), (100.0, 100.0)], true),
        polyline(&[(100.0, 100.0), (150.0, 150.0)], true),
    ]);
    let (grab, commands) = move_corner_near(
        f.session.document(),
        f.scene,
        0,
        None,
        v(102.0, 101.0),
        v(130.0, 90.0),
        6.0,
    )
    .expect("the joint");
    assert_eq!(grab.point, v(100.0, 100.0));
    assert_eq!(grab.joined.len(), 2, "{:?}", grab.joined);
    f.session.apply(commands).expect("valid");
    let after = shapes(&f);
    assert_eq!(ends(&after[0]), vec![v(100.0, 0.0), v(130.0, 90.0)]);
    assert_eq!(ends(&after[1]), vec![v(130.0, 90.0), v(150.0, 150.0)]);
    assert!(after.iter().all(|s| s.is_merged() && s.stroke().is_some()));
    assert!(
        after.iter().all(|s| s.path().len() == 2),
        "straight lines stay straight"
    );
    f.session.undo();
    assert_eq!(ends(&shapes(&f)[1])[0], v(100.0, 100.0), "one undo step");
}

#[test]
fn a_press_near_an_end_takes_the_corner_and_one_along_the_line_takes_the_edge() {
    let f = with_shapes(vec![polyline(&[(0.0, 0.0), (200.0, 0.0)], true)]);
    let d = f.session.document();
    let near_end = grab_at(d, f.scene, 0, None, v(197.0, 2.0), 6.0);
    assert!(
        matches!(&near_end, Some(Grab::Corner(c)) if c.point == v(200.0, 0.0)),
        "{near_end:?}"
    );
    let along = grab_at(d, f.scene, 0, None, v(100.0, 3.0), 6.0);
    assert!(matches!(along, Some(Grab::Edge(_))), "{along:?}");
    assert_eq!(grab_at(d, f.scene, 0, None, v(100.0, 30.0), 6.0), None);
    // A drag through `drag` does what the grab says: the end moves and the line stays straight.
    let Some(grab) = near_end else { return };
    let commands = drag(d, f.scene, &grab, v(200.0, 50.0)).expect("moved");
    let mut f = f;
    f.session.apply(commands).expect("valid");
    assert_eq!(ends(&shapes(&f)[0]), vec![v(0.0, 0.0), v(200.0, 50.0)]);
}

#[test]
fn a_sharp_bend_is_a_corner_and_a_point_the_line_runs_straight_through_is_not() {
    // An elbow at (50, 50); a point at (150, 50) the line runs straight on through.
    let f = with_shapes(vec![polyline(
        &[(0.0, 0.0), (50.0, 50.0), (150.0, 50.0), (250.0, 50.0)],
        true,
    )]);
    let d = f.session.document();
    assert!(corner_at(d, f.scene, 0, None, v(51.0, 49.0), 6.0).is_some());
    assert!(corner_at(d, f.scene, 0, None, v(150.0, 51.0), 6.0).is_none());
    assert!(matches!(
        grab_at(d, f.scene, 0, None, v(150.0, 51.0), 6.0),
        Some(Grab::Edge(_))
    ));
}

#[test]
fn a_corner_of_a_closed_outline_moves_and_both_its_edges_follow() {
    let square = Shape::rect(ShapeId::new(), 0.0, 0.0, 100.0, 100.0, Rgba8::WHITE)
        .expect("rect")
        .merged(true);
    let mut f = with_shapes(vec![square]);
    // The first corner, which the closing edge also ends at.
    let (grab, commands) = move_corner_near(
        f.session.document(),
        f.scene,
        0,
        None,
        v(1.0, 1.0),
        v(-20.0, -20.0),
        6.0,
    )
    .expect("corner");
    assert_eq!(grab.point, DVec2::ZERO);
    f.session.apply(commands).expect("valid");
    let after = ends(&shapes(&f)[0]);
    assert!(after.contains(&v(-20.0, -20.0)), "{after:?}");
    assert!(!after.contains(&DVec2::ZERO), "{after:?}");
    assert!(after.contains(&v(100.0, 100.0)));
    // A side's middle is not a corner.
    assert!(corner_at(f.session.document(), f.scene, 0, None, v(100.0, 50.0), 6.0).is_none());
}

#[test]
fn a_curve_keeps_its_shape_at_a_moved_end() {
    let curve = Shape::new(
        ShapeId::new(),
        vec![
            PathSegment::MoveTo(p(0.0, 0.0)),
            PathSegment::CubicTo(p(30.0, -40.0), p(70.0, -40.0), p(100.0, 0.0)),
        ],
        Rgba8::TRANSPARENT,
    )
    .expect("curve")
    .with_stroke(Stroke::new(1.0, Rgba8::opaque(0, 0, 0)).expect("stroke"))
    .merged(true);
    let mut f = with_shapes(vec![curve]);
    let (_, commands) = move_corner_near(
        f.session.document(),
        f.scene,
        0,
        None,
        v(100.0, 0.0),
        v(110.0, 10.0),
        6.0,
    )
    .expect("end");
    f.session.apply(commands).expect("valid");
    let Some(PathSegment::CubicTo(c1, c2, end)) = shapes(&f)[0].path().get(1).copied() else {
        panic!("still a curve");
    };
    assert_eq!(c1.as_vec(), v(30.0, -40.0), "the other end's handle stays");
    assert_eq!(
        c2.as_vec(),
        v(80.0, -30.0),
        "this end's handle moved with it"
    );
    assert_eq!(end.as_vec(), v(110.0, 10.0));
}

#[test]
fn lines_on_another_layer_and_drawing_objects_are_not_joined() {
    // A drawing object ends at the joint too; it is not merged drawing, so it stays.
    let mut f = with_shapes(vec![
        polyline(&[(0.0, 0.0), (50.0, 0.0)], true),
        polyline(&[(50.0, 0.0), (50.0, 50.0)], false),
    ]);
    let other = add_on_new_layer(
        &mut f,
        FrameSpan::new(
            0,
            NonZeroU32::MIN,
            Content::Shape(polyline(&[(50.0, 0.0), (90.0, 0.0)], true)),
        ),
    );
    let d = f.session.document();
    let grab = corner_at(d, f.scene, 0, Some(f.layer), v(50.0, 0.0), 6.0).expect("corner");
    assert_eq!(
        grab.joined,
        vec![(0, 1)],
        "only the merged line on this layer"
    );
    let commands = move_corner(d, f.scene, &grab, v(60.0, 10.0)).expect("moved");
    f.session.apply(commands).expect("valid");
    let after = shapes(&f);
    assert_eq!(ends(&after[1]), vec![v(50.0, 0.0), v(50.0, 50.0)]);
    let theirs = find_element(f.session.document(), f.scene, other).expect("other");
    assert!(matches!(theirs, Content::Shape(s) if ends(s)[0] == v(50.0, 0.0)));
    // Only a drawing object near the point: nothing to take.
    let object = with_shapes(vec![polyline(&[(0.0, 0.0), (50.0, 0.0)], false)]);
    assert!(
        corner_at(
            object.session.document(),
            object.scene,
            0,
            None,
            v(0.0, 0.0),
            6.0
        )
        .is_none()
    );
    // Another frame has nothing.
    assert!(corner_at(f.session.document(), f.scene, 3, None, v(0.0, 0.0), 6.0).is_none());
}

#[test]
fn bad_numbers_no_corner_and_a_move_of_nothing_are_refused() {
    let f = with_shapes(vec![polyline(&[(0.0, 0.0), (50.0, 0.0)], true)]);
    let d = f.session.document();
    let nan = v(f64::NAN, 0.0);
    assert_eq!(
        move_corner_near(d, f.scene, 0, None, nan, v(1.0, 1.0), 6.0).map(|_| ()),
        Err(ReshapeError::NotFinite)
    );
    assert_eq!(
        move_corner_near(d, f.scene, 0, None, v(0.0, 0.0), nan, 6.0).map(|_| ()),
        Err(ReshapeError::NotFinite)
    );
    assert_eq!(
        move_corner_near(d, f.scene, 0, None, v(25.0, 40.0), v(1.0, 1.0), 6.0).map(|_| ()),
        Err(ReshapeError::NoCorner {
            x: 25.0,
            y: 40.0,
            tolerance: 6.0
        })
    );
    assert_eq!(
        move_corner_near(d, f.scene, 0, None, v(0.0, 0.0), v(0.0, 0.0), 6.0).map(|_| ()),
        Err(ReshapeError::Refused)
    );
    assert!(corner_at(d, f.scene, 0, None, nan, 6.0).is_none());
    // An enormous pull is a valid shape or a refusal, never a panic.
    match move_corner_near(d, f.scene, 0, None, v(0.0, 0.0), v(1e300, -1e300), 6.0) {
        Ok((_, commands)) => assert!(flare_commands::apply_all(d, commands).is_ok()),
        Err(error) => assert_eq!(error, ReshapeError::Refused),
    }
}

#[test]
fn a_pile_of_points_past_the_bound_is_refused() {
    let pile: Vec<(f64, f64)> = std::iter::repeat_n((10.0, 10.0), MAX_JOINED + 2).collect();
    let f = with_shapes(vec![polyline(&pile, true)]);
    let d = f.session.document();
    let grab = corner_at(d, f.scene, 0, None, v(10.0, 10.0), 6.0).expect("corner");
    assert_eq!(
        grab.joined.len(),
        MAX_JOINED + 1,
        "collected one past the bound"
    );
    assert_eq!(
        move_corner(d, f.scene, &grab, v(20.0, 20.0)).map(|_| ()),
        Err(ReshapeError::Refused)
    );
}

#[test]
fn a_new_line_snaps_to_the_nearest_point_on_its_layer() {
    let f = with_shapes(vec![
        polyline(&[(0.0, 0.0), (100.0, 0.0)], true),
        polyline(&[(100.0, 0.0), (100.0, 80.0)], true),
    ]);
    let d = f.session.document();
    assert_eq!(
        joint_near(d, f.scene, 0, f.layer, v(97.0, 4.0), 6.0),
        Some(v(100.0, 0.0))
    );
    assert_eq!(
        joint_near(d, f.scene, 0, f.layer, v(99.0, 79.0), 6.0),
        Some(v(100.0, 80.0))
    );
    assert_eq!(joint_near(d, f.scene, 0, f.layer, v(50.0, 0.0), 6.0), None);
    assert_eq!(
        joint_near(d, f.scene, 0, LayerId::new(), v(100.0, 0.0), 6.0),
        None
    );
}
