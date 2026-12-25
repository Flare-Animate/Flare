#![allow(clippy::expect_used)]

//! Dragging a primitive's handles on the stage, the outline a drag would make, and the refusals of a
//! drag with nothing to drag; the parameters and outlines themselves are in `tests.rs`.

use super::tests::*;
use super::*;
use crate::test_support::*;
use glamx::DVec2;

#[test]
fn a_corner_handle_drag_sets_the_radius_under_the_pointer() {
    let mut f = with_primitive(rect(80.0, 40.0, [0.0; 4]), 0.0, 0.0, false);
    let (primitive, placement) =
        primitive_at(f.session.document(), f.scene, at(&f, 0)).expect("live");
    let top_left = handles(&primitive, placement)
        .into_iter()
        .find(|h| h.handle == Handle::Corner(0))
        .expect("handle")
        .at;
    assert!(
        top_left.distance(DVec2::ZERO) < 1e-9,
        "a square corner's handle is on the corner"
    );
    // 2 units in on each axis: the arc midpoint is at r * (1 - 1/sqrt 2) along each axis.
    let to = top_left + DVec2::new(2.0, 2.0);
    let commands = drag(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::Corner(0),
        to,
    )
    .expect("drag");
    run(&mut f, Some(commands));
    let Some(Primitive::Rect { radii, .. }) = live(&f) else {
        panic!("a rectangle")
    };
    let expected = 4.0 / (2.0 * (1.0 - std::f64::consts::FRAC_1_SQRT_2));
    assert!((radii[0] - expected).abs() < 1e-6, "{radii:?}");
    assert_eq!(radii[1..], [0.0; 3]);
}

#[test]
fn an_oval_handle_sets_its_angle_and_its_hole() {
    let mut f = with_primitive(oval(0.0, 90.0, 0.0, true), 0.0, 0.0, false);
    let (primitive, placement) =
        primitive_at(f.session.document(), f.scene, at(&f, 0)).expect("live");
    let _end_handle = handles(&primitive, placement)
        .into_iter()
        .find(|h| h.handle == Handle::End)
        .expect("end")
        .at;
    // The centre is (50, 50); a point to the lower-left of the centre is at about 135 degrees.
    let to = DVec2::new(50.0 - 30.0, 50.0 + 30.0);
    let commands = drag(f.session.document(), f.scene, at(&f, 0), Handle::End, to).expect("drag");
    run(&mut f, Some(commands));
    let Some(Primitive::Oval { end: angle, .. }) = live(&f) else {
        panic!("an oval")
    };
    assert!((angle - 135.0).abs() < 1e-6, "{angle}");
    // The hole: first set 50 per cent, then the handle is halfway out on the arc's middle.
    let commands = apply(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Change {
            inner: Some(0.5),
            ..Change::default()
        },
    )
    .expect("applied");
    run(&mut f, Some(commands));
    let (primitive, placement) =
        primitive_at(f.session.document(), f.scene, at(&f, 0)).expect("live");
    let hole = handles(&primitive, placement)
        .into_iter()
        .find(|h| h.handle == Handle::Inner)
        .expect("inner")
        .at;
    let centre = DVec2::new(50.0, 50.0);
    let commands = drag(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::Inner,
        centre + (hole - centre) * 0.5,
    )
    .expect("drag");
    run(&mut f, Some(commands));
    let Some(Primitive::Oval { inner, .. }) = live(&f) else {
        panic!("an oval")
    };
    assert!((inner - 0.25).abs() < 1e-6, "{inner}");
}

#[test]
fn a_change_with_no_primitive_is_refused_and_a_handle_on_a_plain_shape_too() {
    let f = fixture();
    assert!(primitive_at(f.session.document(), f.scene, at(&f, 0)).is_none());
    assert_eq!(
        drag(
            f.session.document(),
            f.scene,
            at(&f, 0),
            Handle::Start,
            DVec2::ZERO
        ),
        Err(PrimitiveError::NotPrimitive)
    );
}

#[test]
fn a_preview_is_the_outline_the_drag_then_draws() {
    let mut f = with_primitive(rect(80.0, 40.0, [0.0; 4]), 0.0, 0.0, false);
    let (primitive, placement) =
        primitive_at(f.session.document(), f.scene, at(&f, 0)).expect("live");
    let top_left = handles(&primitive, placement)
        .into_iter()
        .find(|h| h.handle == Handle::Corner(0))
        .expect("handle")
        .at;
    let to = top_left + DVec2::new(3.0, 3.0);
    let shown = preview(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::Corner(0),
        to,
    )
    .expect("preview");
    // Nothing has changed yet.
    assert_eq!(live(&f), Some(rect(80.0, 40.0, [0.0; 4])));
    let commands = drag(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::Corner(0),
        to,
    )
    .expect("drag");
    run(&mut f, Some(commands));
    assert_eq!(
        shown.as_slice(),
        shape_of(&f).path(),
        "the preview is what is drawn"
    );
}
