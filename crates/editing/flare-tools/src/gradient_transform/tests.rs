#![allow(clippy::expect_used)]

use super::*;
use crate::ops::find_span;
use crate::test_support::*;
use flare_core::Transform2D;
use flare_core::{BitmapId, Rgba8};
use flare_document::{Bitmap, FrameSpan, GradientKind, Spread};

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

/// A 10-square with a linear gradient from (0, 0) to (10, 0), in the fixture's keyframe.
fn gradient_fixture() -> Fixture {
    let mut f = fixture();
    let gradient = Gradient::linear(p(0.0, 0.0), p(10.0, 0.0), RED, Rgba8::opaque(0, 0, 255))
        .expect("gradient");
    let shape = Shape::rect(flare_core::ShapeId::new(), 0.0, 0.0, 10.0, 10.0, RED)
        .expect("rect")
        .with_gradient(gradient);
    add(
        &mut f,
        FrameSpan::new(
            0,
            std::num::NonZeroU32::new(6).expect("nz"),
            Content::Shape(shape),
        ),
    );
    f
}

fn gradient_of(f: &Fixture) -> Gradient {
    match find_span(f.session.document(), f.scene, at(f, 0))
        .expect("span")
        .content()
    {
        Content::Shape(shape) => shape.gradient().expect("gradient"),
        _ => panic!("shape"),
    }
}

#[test]
fn a_linear_gradient_has_a_handle_at_each_end() {
    let f = gradient_fixture();
    let found = handles(f.session.document(), f.scene, at(&f, 0));
    assert_eq!(
        found,
        vec![
            (Handle::Start, DVec2::new(0.0, 0.0)),
            (Handle::End, DVec2::new(10.0, 0.0))
        ]
    );
}

#[test]
fn dragging_the_end_moves_it_and_keeps_the_colours_and_kind() {
    let mut f = gradient_fixture();
    let commands = move_handle(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::End,
        p(20.0, 5.0),
    )
    .expect("move");
    f.session.apply(commands).expect("apply");
    let moved = gradient_of(&f);
    assert_eq!((moved.from(), moved.to()), (p(0.0, 0.0), p(20.0, 5.0)));
    assert_eq!(moved.kind(), GradientKind::Linear);
    assert_eq!(moved.spread(), Spread::Pad);
    assert_eq!(moved.stops().len(), 2);
    assert_eq!(moved.stops()[0].color(), RED);
}

#[test]
fn the_ends_cannot_meet_and_a_shape_without_a_fill_has_no_handles() {
    let f = gradient_fixture();
    assert_eq!(
        move_handle(
            f.session.document(),
            f.scene,
            at(&f, 0),
            Handle::End,
            p(0.0, 0.0)
        ),
        Err(GradientTransformError::SamePoint)
    );
    let plain = rect_fixture();
    assert!(handles(plain.session.document(), plain.scene, at(&plain, 0)).is_empty());
    assert_eq!(
        move_handle(
            plain.session.document(),
            plain.scene,
            at(&plain, 0),
            Handle::Start,
            p(1.0, 1.0)
        ),
        Err(GradientTransformError::NoFill)
    );
}

#[test]
fn a_picture_fill_moves_by_its_origin_and_keeps_its_picture() {
    let mut f = fixture();
    let picture = Bitmap::new(BitmapId::new(), "p", 2, 2, vec![255; 16]).expect("bitmap");
    let picture_id = picture.id();
    f.session
        .apply([flare_commands::Command::AddBitmap(picture)])
        .expect("bitmap");
    let fill = BitmapFill::new(picture_id, Transform2D::IDENTITY, true, false).expect("fill");
    let shape = Shape::rect(flare_core::ShapeId::new(), 0.0, 0.0, 10.0, 10.0, RED)
        .expect("rect")
        .with_bitmap_fill(fill);
    add(
        &mut f,
        FrameSpan::new(
            0,
            std::num::NonZeroU32::new(6).expect("nz"),
            Content::Shape(shape),
        ),
    );
    let commands = move_handle(
        f.session.document(),
        f.scene,
        at(&f, 0),
        Handle::Picture,
        p(4.0, 3.0),
    )
    .expect("move");
    f.session.apply(commands).expect("apply");
    let Content::Shape(moved) = find_span(f.session.document(), f.scene, at(&f, 0))
        .expect("span")
        .content()
        .clone()
    else {
        panic!("shape");
    };
    let moved = moved.bitmap_fill().expect("picture fill");
    assert_eq!(moved.bitmap(), picture_id);
    assert!(moved.tiled() && !moved.smooth());
    let origin = moved.transform().as_affine().translation;
    assert!(
        (origin - DVec2::new(4.0, 3.0)).length() < 1e-9,
        "{origin:?}"
    );
}
