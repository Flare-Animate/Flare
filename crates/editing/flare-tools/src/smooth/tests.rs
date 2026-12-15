#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_document::FrameSpan;

#[test]
fn smoothing_a_square_rounds_its_corners_and_keeps_its_place() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 100.0, 100.0));
    let here = at(&f, 0);
    let commands =
        smooth_selection(f.session.document(), f.scene, &[here]).expect("a shape to smooth");
    f.session.apply(commands).expect("apply");
    let Some(Content::Shape(shape)) = find_element(f.session.document(), f.scene, here) else {
        panic!("still a shape");
    };
    assert!(
        shape
            .path()
            .iter()
            .any(|s| matches!(s, PathSegment::CubicTo(..))),
        "curves now"
    );
    let bounds = crate::common::shape_bounds(shape).expect("bounds");
    // The corners are cut round, the sides stay about where they were.
    assert!(bounds.min.x > -2.0 && bounds.max.x < 102.0, "{bounds:?}");
    assert!(bounds.width() > 90.0, "{bounds:?}");
    // Nothing selected that is a shape: nothing to do.
    let mut empty = fixture();
    add(
        &mut empty,
        FrameSpan::new(0, std::num::NonZeroU32::MIN, Content::Empty),
    );
    assert!(smooth_selection(empty.session.document(), empty.scene, &[at(&empty, 0)]).is_none());
}

#[test]
fn a_sliver_too_small_to_soften_does_not_stop_the_rest_of_the_shape() {
    let p = |x: f64, y: f64| flare_core::DocumentPoint::new(x, y).expect("point");
    let path = vec![
        PathSegment::MoveTo(p(0.0, 0.0)),
        PathSegment::LineTo(p(100.0, 0.0)),
        PathSegment::LineTo(p(100.0, 100.0)),
        PathSegment::LineTo(p(0.0, 100.0)),
        PathSegment::Close,
        // What a cut can leave: a closed part with only two points.
        PathSegment::MoveTo(p(200.0, 0.0)),
        PathSegment::LineTo(p(201.0, 0.0)),
        PathSegment::Close,
    ];
    let shape =
        Shape::new(flare_core::ShapeId::new(), path, flare_core::Rgba8::WHITE).expect("shape");
    let soft = smoothed(&shape).expect("smoothed");
    assert!(
        soft.path()
            .iter()
            .any(|s| matches!(s, PathSegment::CubicTo(..))),
        "the square is softened"
    );
}
