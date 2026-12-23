//! Joining the pieces a selection cut a drawing into back into one.
#![allow(clippy::expect_used)]

use emath::Pos2;
use flare_core::{Rgba8, ShapeId};
use flare_document::Shape;

use super::*;
use crate::test_support::*;

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

#[test]
fn a_fill_cut_by_a_box_inside_it_is_joined_back_into_one() {
    let mut f = fixture();
    let rect = Shape::rect(ShapeId::new(), 0.0, 0.0, 100.0, 50.0, RED)
        .expect("rect")
        .merged(true);
    let plan = draw_shapes(
        f.session.document(),
        f.scene,
        Target::Layer(f.layer),
        0,
        None,
        vec![rect],
        "Layer 1",
    )
    .expect("drawn");
    f.session.apply(plan.commands).expect("apply");
    let square = [
        Pos2::new(20.0, 10.0),
        Pos2::new(40.0, 10.0),
        Pos2::new(40.0, 30.0),
        Pos2::new(20.0, 30.0),
    ];
    let (cut, _) = crate::lasso::split_merged(f.session.document(), f.scene, 0, &square)
        .expect("the box cuts it");
    f.session.apply(cut).expect("apply");
    let span = |f: &Fixture| {
        f.session.document().scenes()[0].timeline().layers()[0]
            .span_at(0)
            .expect("keyframe")
            .clone()
    };
    let pieces = span(&f).element_count();
    assert!(pieces >= 2, "cut in parts: {pieces}");
    let all: Vec<SpanRef> = (0..pieces)
        .map(|element| SpanRef {
            layer: f.layer,
            start: 0,
            element,
        })
        .collect();
    let (commands, picked) =
        join_shapes(f.session.document(), f.scene, &all).expect("something to join");
    f.session.apply(commands).expect("apply");
    assert_eq!(span(&f).element_count(), 1, "one fill again");
    assert_eq!(picked.len(), 1);
    let bounds =
        crate::common::span_bounds(f.session.document(), f.scene, picked[0]).expect("bounds");
    assert!((bounds.width() - 100.0).abs() < 0.01 && (bounds.height() - 50.0).abs() < 0.01);
    assert!(
        join_shapes(f.session.document(), f.scene, &picked).is_none(),
        "one shape has nothing to join"
    );
}
