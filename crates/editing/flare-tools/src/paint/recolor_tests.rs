#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::{DocumentPoint, ShapeId};
use flare_document::{FrameSpan, Stroke};
use std::num::NonZeroU32;

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);
const GREEN: Rgba8 = Rgba8::opaque(0, 255, 0);

fn shape_of(f: &Fixture) -> Shape {
    match find_element(f.session.document(), f.scene, at(f, 0)) {
        Some(Content::Shape(shape)) => shape.clone(),
        other => panic!("shape expected, got {other:?}"),
    }
}

fn paint(f: &mut Fixture, fill: Option<&Fill>, stroke: Option<Rgba8>) -> bool {
    match recolor(f.session.document(), f.scene, at(f, 0), fill, stroke) {
        Some(commands) => {
            f.session.apply(commands).expect("applies");
            true
        }
        None => false,
    }
}

fn outlined() -> Fixture {
    let mut f = fixture();
    let shape = Shape::rect(ShapeId::new(), 10.0, 10.0, 100.0, 50.0, RED)
        .expect("rect")
        .with_stroke(Stroke::new(3.0, RED).expect("stroke"));
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)),
    );
    f
}

#[test]
fn the_fill_and_the_line_take_the_colors_that_changed() {
    let mut f = outlined();
    assert!(paint(&mut f, Some(&Fill::Solid(BLUE)), None));
    assert_eq!(shape_of(&f).fill(), BLUE);
    assert_eq!(shape_of(&f).stroke().map(|s| s.color()), Some(RED));
    assert!(paint(&mut f, None, Some(GREEN)));
    let line = shape_of(&f).stroke().expect("line");
    assert_eq!((line.color(), line.width()), (GREEN, 3.0), "only its color");
    assert!(
        !paint(&mut f, Some(&Fill::Solid(BLUE)), Some(GREEN)),
        "already so"
    );
}

#[test]
fn a_gradient_placed_on_the_shape_stays_where_it_is_when_its_colors_change() {
    let mut f = outlined();
    let stops = |end| {
        vec![
            GradientStop::new(0.0, RED).expect("stop"),
            GradientStop::new(1.0, end).expect("stop"),
        ]
    };
    let radial = |end| Fill::Stops {
        kind: GradientKind::Radial,
        spread: Spread::Pad,
        stops: stops(end),
        vertical: false,
    };
    assert!(paint(&mut f, Some(&radial(BLUE)), None));
    let placed = shape_of(&f).gradient().expect("radial");
    // Moved off its first place, as the Gradient Transform tool would.
    let point = |x, y| DocumentPoint::new(x, y).expect("point");
    let moved = Gradient::new(
        GradientKind::Radial,
        point(20.0, 20.0),
        point(40.0, 20.0),
        Spread::Pad,
        placed.stops(),
    )
    .expect("moved");
    let commands = super::super::gradient_transform::set_gradient(
        f.session.document(),
        f.scene,
        at(&f, 0),
        moved,
    )
    .expect("set");
    f.session.apply(commands).expect("applies");
    assert!(paint(&mut f, Some(&radial(GREEN)), None));
    let after = shape_of(&f).gradient().expect("still radial");
    assert_eq!(
        (after.from(), after.to()),
        (point(20.0, 20.0), point(40.0, 20.0))
    );
    assert_eq!(after.stops()[1].color(), GREEN);
    // Another kind is laid across the shape afresh.
    let linear = Fill::Linear {
        start: RED,
        end: BLUE,
        vertical: false,
    };
    assert!(paint(&mut f, Some(&linear), None));
    assert_eq!(
        shape_of(&f).gradient().map(|g| g.kind()),
        Some(GradientKind::Linear)
    );
}
