#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_document::FrameSpan;

#[test]
fn smoothing_a_square_keeps_its_place() {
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
    // The sides stay about where they were.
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

/// A circle of radius 100 drawn by a shaky hand: many short straight pieces, each point off the
/// true circle by up to `shake`.
fn shaky_circle(points: usize, shake: f64) -> Shape {
    let p = |x: f64, y: f64| flare_core::DocumentPoint::new(x, y).expect("point");
    let at = |i: usize| {
        let a = i as f64 / points as f64 * std::f64::consts::TAU;
        // A slow sway of the hand, and a jitter from point to point that is not a pattern a
        // fit could follow.
        let jitter = ((i as f64 * 12.9898).sin() * 43_758.545).fract();
        let r = 100.0 + (3.0 * a).sin() + shake * jitter;
        (200.0 + r * a.cos(), 200.0 + r * a.sin())
    };
    let mut path = vec![PathSegment::MoveTo(p(at(0).0, at(0).1))];
    for i in 1..points {
        path.push(PathSegment::LineTo(p(at(i).0, at(i).1)));
    }
    path.push(PathSegment::Close);
    Shape::new(flare_core::ShapeId::new(), path, flare_core::Rgba8::WHITE).expect("shape")
}

fn cubics(shape: &Shape) -> usize {
    shape
        .path()
        .iter()
        .filter(|s| matches!(s, PathSegment::CubicTo(..)))
        .count()
}

#[test]
fn a_shaky_circle_becomes_a_few_curves_that_stay_round() {
    let drawn = shaky_circle(400, 0.8);
    let soft = smoothed(&drawn).expect("smoothed");
    let pieces = cubics(&soft);
    assert!(pieces <= 10, "{pieces} curves for a circle");
    assert!(
        soft.path().len() < drawn.path().len() / 10,
        "far fewer points"
    );
    // Still the same circle: every point of the new outline sits near radius 100.
    for (contour, _) in crate::common::cut::subpaths(soft.path()) {
        for q in contour {
            let r = (q[0] - 200.0).hypot(q[1] - 200.0);
            assert!((r - 100.0).abs() < 3.0, "radius {r}");
        }
    }
    // Smoothing again does not add points back.
    let again = smoothed(&soft).expect("again");
    assert!(
        cubics(&again) <= pieces + 2,
        "{} after {pieces}",
        cubics(&again)
    );
}

#[test]
fn a_square_keeps_its_corners_and_comes_out_as_four_sides() {
    let p = |x: f64, y: f64| flare_core::DocumentPoint::new(x, y).expect("point");
    let mut path = vec![PathSegment::MoveTo(p(0.0, 0.0))];
    // Each side drawn in many short pieces, as a hand would.
    for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        let from = match path.last() {
            Some(PathSegment::MoveTo(q) | PathSegment::LineTo(q)) => (q.as_vec().x, q.as_vec().y),
            _ => (0.0, 0.0),
        };
        for k in 1..=50 {
            let t = f64::from(k) * 2.0;
            path.push(PathSegment::LineTo(p(from.0 + x * t, from.1 + y * t)));
        }
    }
    path.push(PathSegment::Close);
    let shape =
        Shape::new(flare_core::ShapeId::new(), path, flare_core::Rgba8::WHITE).expect("shape");
    let soft = smoothed(&shape).expect("smoothed");
    assert!(cubics(&soft) <= 6, "{} curves", cubics(&soft));
    let bounds = crate::common::shape_bounds(&soft).expect("bounds");
    assert!(bounds.min.x > -1.0 && bounds.max.x < 101.0, "{bounds:?}");
    assert!(bounds.min.y > -1.0 && bounds.max.y < 101.0, "{bounds:?}");
    assert!(
        bounds.width() > 99.0 && bounds.height() > 99.0,
        "{bounds:?}"
    );
}

#[test]
fn a_shaky_brush_stroke_keeps_its_width_and_length_with_far_fewer_points() {
    use crate::brush::outline;
    use flare_input::PressureCurve;
    // A shaky arc drawn with a round brush six wide, as the Brush leaves it (unsmoothed).
    let samples: Vec<_> = (0..=150)
        .map(|i| {
            let a = f64::from(i) / 150.0 * std::f64::consts::FRAC_PI_2;
            let jitter = ((f64::from(i) * 12.9898).sin() * 43_758.545).fract() * 0.6;
            let r = 150.0 + jitter;
            flare_input::InputSample::new(
                r * a.cos(),
                r * a.sin(),
                1.0,
                flare_input::PointerKind::Pen,
            )
            .expect("sample")
        })
        .collect();
    let path = outline(&samples, 6.0, PressureCurve::default(), 0.0).expect("outline");
    let drawn =
        Shape::new(flare_core::ShapeId::new(), path, flare_core::Rgba8::WHITE).expect("shape");
    let soft = smoothed(&drawn).expect("smoothed");
    assert!(
        soft.path().len() * 4 < drawn.path().len(),
        "{} pieces from {}",
        soft.path().len(),
        drawn.path().len()
    );
    // The same stroke: as long, as wide, in the same place.
    let (before, after) = (drawn_bounds(&drawn), drawn_bounds(&soft));
    for (b, a) in before.into_iter().zip(after) {
        assert!((a - b).abs() < 1.5, "{before:?} became {after:?}");
    }
    // Halfway along, the stroke is still about six wide.
    let middle = crate::common::cut::subpaths(soft.path())
        .into_iter()
        .flat_map(|(c, _)| c)
        .filter(|q| (q[1].atan2(q[0]) - std::f64::consts::FRAC_PI_4).abs() < 0.05)
        .map(|q| q[0].hypot(q[1]))
        .fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(r), hi.max(r)));
    assert!((middle.1 - middle.0 - 6.0).abs() < 1.5, "{middle:?}");
}

/// The least x and y and the most x and y the outline of `shape` reaches, curves followed.
fn drawn_bounds(shape: &Shape) -> [f64; 4] {
    crate::common::cut::subpaths(shape.path())
        .into_iter()
        .flat_map(|(c, _)| c)
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| {
            [
                b[0].min(q[0]),
                b[1].min(q[1]),
                b[2].max(q[0]),
                b[3].max(q[1]),
            ]
        })
}
