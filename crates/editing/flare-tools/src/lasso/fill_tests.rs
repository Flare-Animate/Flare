#![allow(clippy::expect_used)]

use super::fill::{LassoFillError, fill_loop};
use crate::drawing::Target;
use crate::test_support::*;
use flare_core::Rgba8;

const GREEN: Rgba8 = Rgba8::opaque(0, 200, 0);

/// A square loop of side `side` at the origin, as a freehand lasso draws it (many points).
fn square_loop(side: f64, steps: usize) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for i in 0..steps {
        points.push((side * i as f64 / steps as f64, 0.0));
    }
    for i in 0..steps {
        points.push((side, side * i as f64 / steps as f64));
    }
    for i in 0..steps {
        points.push((side - side * i as f64 / steps as f64, side));
    }
    for i in 0..steps {
        points.push((0.0, side - side * i as f64 / steps as f64));
    }
    points
}

#[test]
fn a_loop_is_filled_as_one_new_shape_in_the_fill_colour() {
    let mut f = fixture();
    let commands = fill_loop(
        f.session.document(),
        f.scene,
        Target::Layer(f.layer),
        0,
        &square_loop(20.0, 40),
        GREEN,
    )
    .expect("fill");
    f.session.apply(commands).expect("apply");
    let span = crate::ops::find_span(f.session.document(), f.scene, at(&f, 0)).expect("span");
    assert_eq!(span.element_count(), 1);
    match span.element(0).expect("element") {
        flare_document::Content::Shape(shape) => {
            assert_eq!(shape.fill(), GREEN);
            assert!(shape.stroke().is_none());
        }
        other => panic!("a shape expected, got {other:?}"),
    }
}

#[test]
fn a_huge_freehand_loop_is_thinned_and_still_fills() {
    let f = fixture();
    let loop_points = square_loop(50.0, 2000);
    assert!(loop_points.len() > crate::polygon::MAX_CORNERS);
    assert!(
        fill_loop(
            f.session.document(),
            f.scene,
            Target::Layer(f.layer),
            0,
            &loop_points,
            GREEN
        )
        .is_ok()
    );
}

#[test]
fn a_loop_that_encloses_nothing_or_has_a_bad_point_is_refused() {
    let f = fixture();
    let line = [(0.0, 0.0), (5.0, 5.0), (10.0, 10.0)];
    assert_eq!(
        fill_loop(
            f.session.document(),
            f.scene,
            Target::Layer(f.layer),
            0,
            &line,
            GREEN
        ),
        Err(LassoFillError::NoArea)
    );
    let bad = [(0.0, 0.0), (f64::NAN, 1.0), (1.0, 0.0), (0.0, 1.0)];
    assert_eq!(
        fill_loop(
            f.session.document(),
            f.scene,
            Target::Layer(f.layer),
            0,
            &bad,
            GREEN
        ),
        Err(LassoFillError::NotFinite)
    );
}
