#![allow(clippy::expect_used)]

use super::*;
use crate::ops::find_span;
use crate::test_support::*;
use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, FrameSpan, PathSegment, Shape, Stroke};
use std::num::NonZeroU32;

/// Two 10-wide squares in one keyframe: the bottom one at x 0..10, the top one at x 5..15.
fn overlapping() -> Fixture {
    let mut f = fixture();
    let top = rect_span(0, 6, 5.0, 0.0, 10.0, 10.0).content().clone();
    add(
        &mut f,
        rect_span(0, 6, 0.0, 0.0, 10.0, 10.0)
            .with_extras(vec![top])
            .expect("extras"),
    );
    f
}

/// The x extent of each element of the keyframe at 0, bottom first.
fn extents(f: &Fixture) -> Vec<(f32, f32)> {
    let span = find_span(f.session.document(), f.scene, at(f, 0)).expect("span");
    span.elements()
        .map(|content| match content {
            Content::Shape(shape) => {
                let b = crate::common::shape_bounds(&shape).expect("bounds");
                (b.min.x, b.max.x)
            }
            other => panic!("a shape expected, got {other:?}"),
        })
        .collect()
}

fn run_op(f: &mut Fixture, op: CombineOp) -> Result<(), CombineError> {
    let targets = [element(f, 0, 0), element(f, 0, 1)];
    let commands = combine(f.session.document(), f.scene, &targets, op)?;
    f.session.apply(commands).expect("apply");
    Ok(())
}

#[test]
fn union_is_one_shape_covering_both_squares() {
    let mut f = overlapping();
    run_op(&mut f, CombineOp::Union).expect("union");
    let spans = extents(&f);
    assert_eq!(spans.len(), 1, "one shape is left");
    assert!(
        (spans[0].0 - 0.0).abs() < 1e-3 && (spans[0].1 - 15.0).abs() < 1e-3,
        "{spans:?}"
    );
}

#[test]
fn intersect_keeps_only_the_shared_area() {
    let mut f = overlapping();
    run_op(&mut f, CombineOp::Intersect).expect("intersect");
    let spans = extents(&f);
    assert_eq!(spans.len(), 1);
    assert!(
        (spans[0].0 - 5.0).abs() < 1e-3 && (spans[0].1 - 10.0).abs() < 1e-3,
        "{spans:?}"
    );
}

#[test]
fn punch_cuts_the_top_out_of_the_shape_under_it_and_removes_the_top() {
    let mut f = overlapping();
    run_op(&mut f, CombineOp::Punch).expect("punch");
    let spans = extents(&f);
    assert_eq!(spans.len(), 1, "the top shape is gone");
    assert!(
        (spans[0].0 - 0.0).abs() < 1e-3 && (spans[0].1 - 5.0).abs() < 1e-3,
        "{spans:?}"
    );
}

#[test]
fn crop_keeps_what_lies_inside_the_top_and_removes_the_top() {
    let mut f = overlapping();
    run_op(&mut f, CombineOp::Crop).expect("crop");
    let spans = extents(&f);
    assert_eq!(spans.len(), 1);
    assert!(
        (spans[0].0 - 5.0).abs() < 1e-3 && (spans[0].1 - 10.0).abs() < 1e-3,
        "{spans:?}"
    );
}

#[test]
fn combining_is_one_undo_step() {
    let mut f = overlapping();
    run_op(&mut f, CombineOp::Union).expect("union");
    assert!(f.session.undo());
    assert_eq!(extents(&f).len(), 2, "both shapes are back");
}

#[test]
fn shapes_that_do_not_overlap_have_nothing_in_common() {
    let mut f = fixture();
    let far = rect_span(0, 6, 50.0, 0.0, 10.0, 10.0).content().clone();
    add(
        &mut f,
        rect_span(0, 6, 0.0, 0.0, 10.0, 10.0)
            .with_extras(vec![far])
            .expect("extras"),
    );
    assert_eq!(
        run_op(&mut f, CombineOp::Intersect),
        Err(CombineError::Nothing)
    );
    assert_eq!(extents(&f).len(), 2, "nothing changed");
}

#[test]
fn a_single_shape_a_line_or_shapes_in_two_keyframes_are_refused() {
    let f = overlapping();
    let doc = f.session.document();
    assert_eq!(
        combine(doc, f.scene, &[element(&f, 0, 0)], CombineOp::Union),
        Err(CombineError::TooFew)
    );
    let line = Shape::new(
        ShapeId::new(),
        vec![
            PathSegment::MoveTo(flare_core::DocumentPoint::new(0.0, 0.0).expect("p")),
            PathSegment::LineTo(flare_core::DocumentPoint::new(9.0, 0.0).expect("p")),
        ],
        Rgba8::TRANSPARENT,
    )
    .expect("line")
    .with_stroke(Stroke::new(2.0, Rgba8::opaque(0, 0, 0)).expect("stroke"));
    let mut g = fixture();
    let span = FrameSpan::new(0, NonZeroU32::new(6).expect("nz"), Content::Shape(line));
    add(
        &mut g,
        span.with_extras(vec![rect_span(0, 6, 0.0, 0.0, 4.0, 4.0).content().clone()])
            .expect("extras"),
    );
    assert_eq!(
        combine(
            g.session.document(),
            g.scene,
            &[element(&g, 0, 0), element(&g, 0, 1)],
            CombineOp::Union
        ),
        Err(CombineError::NotFilled)
    );
    let mut h = fixture();
    add(&mut h, rect_span(0, 2, 0.0, 0.0, 10.0, 10.0));
    add(&mut h, rect_span(2, 2, 0.0, 0.0, 10.0, 10.0));
    let split = [at(&h, 0), at(&h, 2)];
    assert_eq!(
        combine(h.session.document(), h.scene, &split, CombineOp::Union),
        Err(CombineError::NotOneKeyframe)
    );
}

#[test]
fn an_operation_has_a_name_that_parses_back() {
    for op in CombineOp::ALL {
        assert_eq!(CombineOp::parse(op.key()), Some(op));
    }
    assert_eq!(CombineOp::parse("PUNCH"), Some(CombineOp::Punch));
    assert_eq!(CombineOp::parse("merge"), None);
}
