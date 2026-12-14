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
