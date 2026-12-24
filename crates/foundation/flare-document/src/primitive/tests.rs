#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use crate::{PathSegment, Shape, Stroke};
use flare_core::{DocumentPoint, Rgba8, ShapeId};

fn rect() -> Primitive {
    Primitive::Rect {
        w: 120.0,
        h: 80.0,
        radii: [10.0, 0.0, -15.0, 4.0],
    }
}

fn oval() -> Primitive {
    Primitive::Oval {
        w: 60.0,
        h: 40.0,
        start: 20.0,
        end: 300.0,
        inner: 0.35,
        closed: true,
    }
}

/// A shape drawn from `p`, placed by `placement` (identity when none).
fn shape_at(p: Primitive, placement: DAffine2) -> Shape {
    let path = place(&p.outline().expect("an outline"), placement).expect("placed");
    Shape::new(ShapeId::new(), path, Rgba8::new(10, 20, 30, 255))
        .expect("a shape")
        .with_primitive(p)
}

#[test]
fn a_fresh_primitive_is_live_at_any_placement() {
    for p in [rect(), oval()] {
        let plain = shape_at(p, DAffine2::IDENTITY);
        assert_eq!(plain.live_primitive(), Some(p.sanitized()));
        // Moved, doubled, turned and sheared: the same primitive, placed differently.
        let placement = DAffine2::from_cols_array(&[1.5, 0.4, -0.3, 0.8, 300.0, -40.0]);
        let moved = shape_at(p, placement);
        assert_eq!(moved.live_primitive(), Some(p.sanitized()), "{p:?}");
        let (_, found) = moved.primitive_frame().expect("live");
        assert!(found.abs_diff_eq(placement, 1e-6), "{found:?}");
    }
}

#[test]
fn an_edited_outline_is_no_primitive() {
    let sh = shape_at(rect(), DAffine2::IDENTITY);
    let mut path = sh.path().to_vec();
    if let PathSegment::LineTo(p) = &mut path[1] {
        *p = DocumentPoint::new(p.as_vec().x + 3.0, p.as_vec().y).expect("point");
    }
    let edited = Shape::new(sh.id(), path, sh.fill())
        .expect("shape")
        .painted_like(&sh);
    assert_eq!(
        edited.live_primitive(),
        None,
        "a moved point is no primitive"
    );
    // The parameters are kept, unused, so undo of the edit brings the primitive back.
    assert_eq!(edited.primitive_params(), Some(&rect()));
    let plain = Shape::new(sh.id(), sh.path().to_vec(), sh.fill()).expect("shape");
    assert_eq!(plain.live_primitive(), None, "a shape with no parameters");
    assert_eq!(
        shape_at(rect(), DAffine2::IDENTITY)
            .without_primitive()
            .live_primitive(),
        None
    );
}

#[test]
fn other_parameters_draw_another_outline() {
    let sh = shape_at(rect(), DAffine2::IDENTITY);
    let other = sh.clone().with_primitive(Primitive::Rect {
        w: 120.0,
        h: 81.0,
        radii: [10.0, 0.0, -15.0, 4.0],
    });
    assert_eq!(other.live_primitive(), None);
}

#[test]
fn hostile_parameters_are_held_to_their_ranges() {
    let p = Primitive::Rect {
        w: f64::INFINITY,
        h: -40.0,
        radii: [f64::NAN, 1e30, -1e30, 3.0],
    }
    .sanitized();
    assert_eq!(
        p,
        Primitive::Rect {
            w: 0.0,
            h: 40.0,
            radii: [0.0; 4]
        }
    );
    let o = Primitive::Oval {
        w: 1e30,
        h: 5.0,
        start: -90.0,
        end: f64::NAN,
        inner: 7.0,
        closed: true,
    }
    .sanitized();
    assert_eq!(
        o,
        Primitive::Oval {
            w: MAX_SIDE,
            h: 5.0,
            start: 270.0,
            end: 0.0,
            inner: MAX_INNER,
            closed: true
        }
    );
    for q in [p, o] {
        let outline = q.outline().expect("finite outline");
        assert!(outline.iter().all(|s| match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => p.as_vec().is_finite(),
            PathSegment::CubicTo(a, b, c) => [a, b, c].iter().all(|p| p.as_vec().is_finite()),
            PathSegment::Close => true,
        }));
    }
}

#[test]
fn an_oval_part_is_open_only_when_not_closed() {
    let open = Primitive::Oval {
        w: 10.0,
        h: 10.0,
        start: 0.0,
        end: 90.0,
        inner: 0.0,
        closed: false,
    };
    assert!(open.is_open());
    let same_angles = Primitive::Oval {
        w: 10.0,
        h: 10.0,
        start: 40.0,
        end: 40.0,
        inner: 0.0,
        closed: false,
    };
    assert!(!same_angles.is_open(), "equal angles are the whole oval");
    assert!(!rect().is_open());
    // A whole oval with no hole is the Oval tool's outline: eight arcs and a close.
    let whole = Primitive::Oval {
        w: 100.0,
        h: 100.0,
        start: 0.0,
        end: 0.0,
        inner: 0.0,
        closed: true,
    };
    let segments = whole.outline().expect("outline");
    assert_eq!(segments.len(), 10);
}

#[test]
fn a_zero_size_primitive_has_no_placement() {
    let flat = Primitive::Rect {
        w: 0.0,
        h: 0.0,
        radii: [0.0; 4],
    };
    let sh = Shape::new(
        ShapeId::new(),
        vec![
            PathSegment::MoveTo(DocumentPoint::new(0.0, 0.0).expect("point")),
            PathSegment::LineTo(DocumentPoint::new(0.0, 0.0).expect("point")),
            PathSegment::Close,
        ],
        Rgba8::TRANSPARENT,
    )
    .expect("shape")
    .with_primitive(flat);
    assert_eq!(sh.live_primitive(), None);
}

#[test]
fn stroke_does_not_change_the_outline() {
    let stroke = Stroke::new(2.0, Rgba8::new(0, 0, 0, 255)).expect("stroke");
    let sh = shape_at(rect(), DAffine2::IDENTITY).with_stroke(stroke);
    assert_eq!(sh.live_primitive(), Some(rect()));
}

#[test]
fn a_merged_or_warped_shape_is_no_primitive() {
    let sh = shape_at(rect(), DAffine2::IDENTITY);
    assert_eq!(
        sh.clone().merged(true).live_primitive(),
        None,
        "merged drawing is not a drawing object"
    );
    let warped = sh.with_warp(crate::Warp::empty());
    assert_eq!(
        warped.live_primitive(),
        Some(rect()),
        "an empty warp is no warp"
    );
}
