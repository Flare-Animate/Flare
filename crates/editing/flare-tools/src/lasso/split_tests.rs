#![allow(clippy::expect_used)]

use emath::Pos2;
use flare_document::{Content, FrameSpan};

use crate::common::{find_element, shape_bounds};
use crate::lasso::split_merged;
use crate::test_support::*;

fn merged_square() -> FrameSpan {
    let span = rect_span(0, 1, 0.0, 0.0, 100.0, 100.0);
    let Content::Shape(shape) = span.content().clone() else {
        panic!("a shape")
    };
    span.with_element(0, Content::Shape(shape.merged(true)))
        .expect("merged")
}

fn right_half() -> Vec<Pos2> {
    vec![
        Pos2::new(50.0, -10.0),
        Pos2::new(150.0, -10.0),
        Pos2::new(150.0, 110.0),
        Pos2::new(50.0, 110.0),
    ]
}

#[test]
fn a_box_across_merged_drawing_cuts_it_and_picks_the_part_inside() {
    let mut f = fixture();
    add(&mut f, merged_square());
    let (commands, picked) =
        split_merged(f.session.document(), f.scene, 0, &right_half()).expect("a cut");
    f.session.apply(commands).expect("apply");
    assert_eq!(picked.len(), 1);
    let Some(Content::Shape(inside)) = find_element(f.session.document(), f.scene, picked[0])
    else {
        panic!("a shape")
    };
    let bounds = shape_bounds(inside).expect("bounds");
    assert!((bounds.min.x - 50.0).abs() < 0.5 && (bounds.max.x - 100.0).abs() < 0.5);
    assert!(inside.is_merged());
    // The left half is still there beside it.
    let span = f.session.document().scenes()[0].timeline().layers()[0]
        .span_at(0)
        .expect("span");
    assert_eq!(span.elements().count(), 2);
}

#[test]
fn a_drawing_object_or_a_box_around_everything_cuts_nothing() {
    let mut f = fixture();
    add(&mut f, object_span(0, 1, 0.0, 0.0, 100.0, 100.0));
    assert!(split_merged(f.session.document(), f.scene, 0, &right_half()).is_none());
    let mut g = fixture();
    add(&mut g, merged_square());
    let all = vec![
        Pos2::new(-10.0, -10.0),
        Pos2::new(110.0, -10.0),
        Pos2::new(110.0, 110.0),
        Pos2::new(-10.0, 110.0),
    ];
    assert!(split_merged(g.session.document(), g.scene, 0, &all).is_none());
}
