#![allow(clippy::expect_used)]

use super::*;
use crate::shape_tools::Paint;
use crate::test_support::*;
use flare_core::{DocumentPoint, Rgba8};
use flare_document::{Content, FrameSpan, PathSegment, Shape, Stroke};
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

const BLUE: Rgba8 = Rgba8::opaque(0x33, 0x66, 0xcc);

pub(super) fn paint(stroke: bool) -> Paint {
    Paint {
        fill: BLUE,
        stroke: stroke.then(|| Stroke::new(2.0, RED).expect("stroke")),
    }
}

pub(super) fn rect(w: f64, h: f64, radii: [f64; 4]) -> Primitive {
    Primitive::Rect { w, h, radii }
}

pub(super) fn oval(start: f64, end: f64, inner: f64, closed: bool) -> Primitive {
    Primitive::Oval {
        w: 100.0,
        h: 100.0,
        start,
        end,
        inner,
        closed,
    }
}

/// A fixture with `primitive` drawn with its box at (`x`, `y`) in its keyframe at 0.
pub(super) fn with_primitive(primitive: Primitive, x: f64, y: f64, stroke: bool) -> Fixture {
    let mut f = fixture();
    let shape = draw(primitive, x, y, &paint(stroke)).expect("drawn");
    add(&mut f, span_of(shape));
    f
}

pub(super) fn span_of(shape: Shape) -> FrameSpan {
    FrameSpan::new(
        0,
        NonZeroU32::new(6).expect("nonzero"),
        Content::Shape(shape),
    )
}

pub(super) fn live(f: &Fixture) -> Option<Primitive> {
    primitive_at(f.session.document(), f.scene, at(f, 0)).map(|(p, _)| p)
}

pub(super) fn shape_of(f: &Fixture) -> Shape {
    match crate::common::find_element(f.session.document(), f.scene, at(f, 0)) {
        Some(Content::Shape(shape)) => shape.clone(),
        _ => panic!("a shape"),
    }
}

/// Replaces the element at 0 with `shape` by a direct command, as a hand edit would.
pub(super) fn put(f: &mut Fixture, shape: Shape) {
    let replaced = crate::common::replace_element(
        f.session.document(),
        f.scene,
        at(f, 0),
        Content::Shape(shape),
    )
    .expect("replaced");
    run(f, Some(replaced));
}

/// Whether `(x, y)` is inside the outline, by the even-odd rule over its flattened points.
pub(super) fn inside(path: &[PathSegment], x: f64, y: f64) -> bool {
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for s in path {
        match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => {
                pts.push((p.as_vec().x, p.as_vec().y))
            }
            PathSegment::CubicTo(a, b, p) => {
                for q in [a, b, p] {
                    pts.push((q.as_vec().x, q.as_vec().y));
                }
            }
            PathSegment::Close => {}
        }
    }
    let mut hit = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            hit = !hit;
        }
    }
    hit
}

/// The box round the outline: (min x, min y, max x, max y), over its points.
pub(super) fn bounds(path: &[PathSegment]) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for s in path {
        let pts: Vec<DocumentPoint> = match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => vec![*p],
            PathSegment::CubicTo(a, c, p) => vec![*a, *c, *p],
            PathSegment::Close => vec![],
        };
        for p in pts {
            let v = p.as_vec();
            b = (b.0.min(v.x), b.1.min(v.y), b.2.max(v.x), b.3.max(v.y));
        }
    }
    b
}

#[test]
fn a_drawn_rectangle_is_a_primitive_with_its_corners_cut() {
    let f = with_primitive(rect(80.0, 40.0, [8.0, 0.0, 0.0, 0.0]), 10.0, 20.0, false);
    let shape = shape_of(&f);
    assert_eq!(
        shape.live_primitive(),
        Some(rect(80.0, 40.0, [8.0, 0.0, 0.0, 0.0]))
    );
    assert!(!shape.is_merged(), "a primitive is a drawing object");
    assert_eq!(
        bounds(shape.path()),
        (10.0, 20.0, 90.0, 60.0),
        "the box it was drawn in"
    );
    assert!(inside(shape.path(), 50.0, 40.0));
    assert!(
        !inside(shape.path(), 10.5, 20.5),
        "the rounded corner is cut away"
    );
    assert!(inside(shape.path(), 89.0, 59.0));
}

#[test]
fn setting_a_corner_radius_redraws_the_outline_in_one_step() {
    let mut f = with_primitive(rect(80.0, 40.0, [0.0; 4]), 0.0, 0.0, false);
    let before = shape_of(&f).path().to_vec();
    let commands = apply(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Change {
            radii: Some([0.0, 0.0, 0.0, 12.0]),
            ..Change::default()
        },
    )
    .expect("applied");
    run(&mut f, Some(commands));
    assert_eq!(live(&f), Some(rect(80.0, 40.0, [0.0, 0.0, 0.0, 12.0])));
    assert_ne!(shape_of(&f).path(), before.as_slice());
    assert_eq!(
        bounds(shape_of(&f).path()),
        (0.0, 0.0, 80.0, 40.0),
        "the box stays"
    );
    assert!(
        !inside(shape_of(&f).path(), 1.0, 39.0),
        "the bottom-left corner is rounded"
    );
    // Changing nothing is no edit.
    assert!(
        apply(f.session.document(), f.scene, at(&f, 0), Change::default())
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn a_moved_and_turned_primitive_keeps_its_parameters_and_placement() {
    let mut f = with_primitive(rect(80.0, 40.0, [10.0; 4]), 0.0, 0.0, false);
    let shape = shape_of(&f);
    let placement = DAffine2::from_cols_array(&[0.0, 1.0, -1.0, 0.0, 200.0, 50.0]);
    let path = flare_document::primitive::place(shape.path(), placement).expect("placed");
    put(
        &mut f,
        Shape::new(shape.id(), path, shape.fill())
            .expect("shape")
            .painted_like(&shape)
            .with_primitive(rect(80.0, 40.0, [10.0; 4])),
    );
    assert_eq!(
        live(&f),
        Some(rect(80.0, 40.0, [10.0; 4])),
        "still a primitive"
    );
    let commands = apply(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Change {
            radii: Some([2.0; 4]),
            ..Change::default()
        },
    )
    .expect("applied");
    run(&mut f, Some(commands));
    let b = bounds(shape_of(&f).path());
    // Turned a quarter, the 80 by 40 box is 40 wide and 80 tall, centred at (200, 50) moved.
    assert!(
        (b.2 - b.0 - 40.0).abs() < 1e-6 && (b.3 - b.1 - 80.0).abs() < 1e-6,
        "{b:?}"
    );
}

#[test]
fn an_edited_outline_is_refused_and_says_so() {
    let mut f = with_primitive(rect(80.0, 40.0, [0.0; 4]), 0.0, 0.0, false);
    let shape = shape_of(&f);
    let mut path = shape.path().to_vec();
    path[1] = PathSegment::LineTo(DocumentPoint::new(40.0, 0.0).expect("point"));
    put(
        &mut f,
        Shape::new(shape.id(), path, shape.fill())
            .expect("shape")
            .painted_like(&shape),
    );
    assert_eq!(live(&f), None, "a moved point is no primitive");
    assert_eq!(
        apply(
            f.session.document(),
            f.scene,
            at(&f, 0),
            Change {
                w: Some(10.0),
                ..Change::default()
            }
        ),
        Err(PrimitiveError::NotPrimitive)
    );
}

#[test]
fn an_option_the_kind_does_not_have_is_refused() {
    let f = with_primitive(rect(80.0, 40.0, [0.0; 4]), 0.0, 0.0, false);
    assert_eq!(
        apply(
            f.session.document(),
            f.scene,
            at(&f, 0),
            Change {
                start: Some(10.0),
                ..Change::default()
            }
        ),
        Err(PrimitiveError::WrongOption("start or end"))
    );
    let g = with_primitive(oval(0.0, 0.0, 0.0, true), 0.0, 0.0, false);
    assert_eq!(
        apply(
            g.session.document(),
            g.scene,
            at(&g, 0),
            Change {
                radii: Some([1.0; 4]),
                ..Change::default()
            }
        ),
        Err(PrimitiveError::WrongOption("radii"))
    );
}

#[test]
fn an_oval_angle_and_hole_are_set_and_range_checked() {
    let mut f = with_primitive(oval(0.0, 0.0, 0.0, true), 0.0, 0.0, false);
    for bad in [
        Change {
            start: Some(400.0),
            ..Change::default()
        },
        Change {
            inner: Some(1.0),
            ..Change::default()
        },
        Change {
            inner: Some(f64::NAN),
            ..Change::default()
        },
        Change {
            w: Some(0.0),
            ..Change::default()
        },
    ] {
        assert!(
            apply(f.session.document(), f.scene, at(&f, 0), bad).is_err(),
            "{bad:?}"
        );
    }
    let commands = apply(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Change {
            start: Some(0.0),
            end: Some(270.0),
            inner: Some(0.5),
            ..Change::default()
        },
    )
    .expect("applied");
    run(&mut f, Some(commands));
    assert_eq!(live(&f), Some(oval(0.0, 270.0, 0.5, true)));
    // The oval is centred on (50, 50). The quarter from 270 to 360 degrees is cut out, the ring
    // between the hole (half the radius) and the edge is there, and the centre is in the hole.
    let at_deg = |deg: f64, r: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        (50.0 + r * c, 50.0 + r * s)
    };
    let (x, y) = at_deg(315.0, 40.0);
    assert!(
        !inside(shape_of(&f).path(), x, y),
        "the part past 270 is cut out"
    );
    let (x, y) = at_deg(135.0, 40.0);
    assert!(inside(shape_of(&f).path(), x, y), "the ring is there");
    assert!(!inside(shape_of(&f).path(), 50.0, 50.0), "the hole is open");
}

#[test]
fn an_open_arc_has_no_fill_and_needs_a_stroke() {
    assert!(matches!(
        draw(oval(0.0, 90.0, 0.0, false), 0.0, 0.0, &paint(false)),
        Err(PrimitiveError::OpenNeedsStroke)
    ));
    let mut f = with_primitive(oval(0.0, 0.0, 0.0, true), 0.0, 0.0, true);
    let commands = apply(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Change {
            end: Some(90.0),
            closed: Some(false),
            ..Change::default()
        },
    )
    .expect("applied");
    run(&mut f, Some(commands));
    assert_eq!(
        shape_of(&f).fill(),
        Rgba8::TRANSPARENT,
        "an open arc has no fill"
    );
    assert_eq!(live(&f), Some(oval(0.0, 90.0, 0.0, false)));
    let bare = with_primitive(oval(0.0, 0.0, 0.0, true), 0.0, 0.0, false);
    assert_eq!(
        apply(
            bare.session.document(),
            bare.scene,
            at(&bare, 0),
            Change {
                closed: Some(false),
                end: Some(90.0),
                ..Change::default()
            }
        ),
        Err(PrimitiveError::OpenNeedsStroke)
    );
}

#[test]
fn break_apart_leaves_the_same_outline_as_a_plain_shape() {
    let mut f = with_primitive(rect(80.0, 40.0, [5.0; 4]), 0.0, 0.0, false);
    let before = shape_of(&f).path().to_vec();
    let commands = break_apart(f.session.document(), f.scene, at(&f, 0)).expect("breaks apart");
    run(&mut f, Some(commands));
    let shape = shape_of(&f);
    assert_eq!(shape.path(), before.as_slice(), "the same outline");
    assert_eq!(shape.live_primitive(), None, "no longer a primitive");
    assert!(break_apart(f.session.document(), f.scene, at(&f, 0)).is_none());
}

/// A tween never leaves a primitive's parameters on an in-between that does not draw them: a shape
/// tween between two primitives morphs their outlines into ordinary shapes, while a moved primitive
/// (what a motion tween does to it) stays one.
#[test]
fn a_shape_tween_gives_plain_in_betweens_and_a_motion_keeps_the_primitive() {
    let from = draw(rect(80.0, 40.0, [8.0; 4]), 0.0, 0.0, &paint(false)).expect("drawn");
    let to = draw(rect(80.0, 40.0, [8.0; 4]), 100.0, 0.0, &paint(false)).expect("drawn");
    let mid = flare_eval::inbetween_content(
        &Content::Shape(from.clone()),
        &Content::Shape(to.clone()),
        &[],
        0.5,
    )
    .expect("an in-between");
    let Content::Shape(mid) = mid else {
        panic!("a shape")
    };
    assert_eq!(
        mid.live_primitive(),
        None,
        "the in-between is an ordinary outline"
    );
    assert!(from.live_primitive().is_some() && to.live_primitive().is_some());
    // A motion moves the outline by a placement, and the primitive goes with it.
    let moved = flare_document::primitive::place(
        from.path(),
        glamx::DAffine2::from_translation(DVec2::new(30.0, 5.0)),
    )
    .expect("placed");
    let moved = Shape::new(from.id(), moved, from.fill())
        .expect("shape")
        .painted_like(&from);
    assert_eq!(moved.live_primitive(), from.live_primitive());
}
