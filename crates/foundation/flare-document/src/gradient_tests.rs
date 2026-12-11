#![allow(clippy::expect_used)]

use flare_core::{DocumentPoint, Rgba8};

use super::*;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn stop(offset: f64, color: Rgba8) -> GradientStop {
    GradientStop::new(offset, color).expect("stop")
}

#[test]
fn a_two_colour_linear_gradient_is_the_default_shape() {
    let g = Gradient::linear(
        p(0.0, 0.0),
        p(10.0, 0.0),
        Rgba8::new(0, 0, 0, 255),
        Rgba8::WHITE,
    )
    .expect("ok");
    assert_eq!(g.kind(), GradientKind::Linear);
    assert_eq!(g.spread(), Spread::Pad);
    assert_eq!(g.stops().len(), 2);
    assert_eq!(
        (g.start(), g.end()),
        (Rgba8::new(0, 0, 0, 255), Rgba8::WHITE)
    );
    assert!(!g.is_invisible());
}

#[test]
fn the_stop_count_is_bounded_at_both_ends() {
    let one = [stop(0.0, Rgba8::new(0, 0, 0, 255))];
    assert_eq!(
        Gradient::new(
            GradientKind::Linear,
            p(0.0, 0.0),
            p(1.0, 0.0),
            Spread::Pad,
            &one
        ),
        Err(GradientError::StopCount { got: 1 })
    );
    let many: Vec<GradientStop> = (0..=MAX_GRADIENT_STOPS)
        .map(|i| stop(i as f64 / MAX_GRADIENT_STOPS as f64, Rgba8::WHITE))
        .collect();
    assert_eq!(
        Gradient::new(
            GradientKind::Linear,
            p(0.0, 0.0),
            p(1.0, 0.0),
            Spread::Pad,
            &many
        ),
        Err(GradientError::StopCount {
            got: MAX_GRADIENT_STOPS + 1
        })
    );
    let sixteen = &many[..MAX_GRADIENT_STOPS];
    assert!(
        Gradient::new(
            GradientKind::Radial,
            p(0.0, 0.0),
            p(1.0, 0.0),
            Spread::Repeat,
            sixteen
        )
        .is_ok()
    );
}

#[test]
fn stops_must_be_sorted_and_within_zero_to_one() {
    let unsorted = [stop(0.7, Rgba8::new(0, 0, 0, 255)), stop(0.2, Rgba8::WHITE)];
    assert_eq!(
        Gradient::new(
            GradientKind::Linear,
            p(0.0, 0.0),
            p(1.0, 0.0),
            Spread::Pad,
            &unsorted
        ),
        Err(GradientError::Unsorted)
    );
    // Equal offsets are a hard edge, which is allowed.
    let hard = [stop(0.5, Rgba8::new(0, 0, 0, 255)), stop(0.5, Rgba8::WHITE)];
    assert!(
        Gradient::new(
            GradientKind::Linear,
            p(0.0, 0.0),
            p(1.0, 0.0),
            Spread::Pad,
            &hard
        )
        .is_ok()
    );
    for bad in [f64::NAN, f64::INFINITY, -0.1, 1.5] {
        assert!(matches!(
            GradientStop::new(bad, Rgba8::new(0, 0, 0, 255)),
            Err(GradientError::Offset(_))
        ));
    }
}

#[test]
fn a_gradient_needs_two_different_points() {
    let two = [stop(0.0, Rgba8::new(0, 0, 0, 255)), stop(1.0, Rgba8::WHITE)];
    assert_eq!(
        Gradient::new(
            GradientKind::Radial,
            p(3.0, 3.0),
            p(3.0, 3.0),
            Spread::Pad,
            &two
        ),
        Err(GradientError::SamePoint)
    );
}

#[test]
fn an_all_transparent_gradient_paints_nothing() {
    let clear = Gradient::linear(
        p(0.0, 0.0),
        p(1.0, 0.0),
        Rgba8::TRANSPARENT,
        Rgba8::TRANSPARENT,
    )
    .expect("ok");
    assert!(clear.is_invisible());
}
