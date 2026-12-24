//! A variable-width stroke drawn: its outline is filled where the widths put it, a uniform stroke
//! is drawn as it always was, and picking follows the drawn outline, not the nominal width.
#![allow(clippy::expect_used)]
use super::*;
use crate::paint::bez_path;
use flare_core::DocumentPoint;
use flare_document::{PathSegment, ProfilePreset, Stroke};
use vello_cpu::kurbo::Shape as _;

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

/// A horizontal line from x 4 to x 36 at y 20, stroked 8 wide.
fn line(profile: Option<flare_document::WidthProfile>) -> Shape {
    let path = vec![
        PathSegment::MoveTo(point(4.0, 20.0)),
        PathSegment::LineTo(point(36.0, 20.0)),
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::opaque(0, 0, 0))
        .expect("line")
        .with_stroke(Stroke::new(8.0, RED).expect("stroke"));
    match profile {
        Some(profile) => shape.with_width(profile),
        None => shape,
    }
}

fn one_line(shape: Shape) -> (Document, SceneId) {
    scene_with(vec![span(Content::Shape(shape))], vec![])
}

fn red_at(image: &Image, x: u32, y: u32) -> bool {
    image.pixel(x, y).expect("pixel") == RED
}

#[test]
fn a_taper_is_drawn_thin_at_its_ends_and_full_in_the_middle() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    let (doc, id) = one_line(line(Some(taper)));
    let image = draw_sized(&doc, id, Rgba8::WHITE, 40, 40);
    assert!(red_at(&image, 20, 20), "full width at the middle");
    assert!(
        red_at(&image, 20, 17),
        "and as wide as 4 units either side there"
    );
    assert!(
        !red_at(&image, 6, 16),
        "a thin end does not reach as far as the nominal width"
    );
}

#[test]
fn a_uniform_stroke_is_drawn_at_its_width_everywhere() {
    let (doc, id) = one_line(line(None));
    let image = draw_sized(&doc, id, Rgba8::WHITE, 40, 40);
    assert!(
        red_at(&image, 6, 16),
        "the nominal width holds at the end too"
    );
    assert!(red_at(&image, 20, 17));
}

#[test]
fn picking_follows_the_drawn_outline() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    let (doc, _) = one_line(line(Some(taper)));
    let scene = doc.scenes()[0].id();
    let frame = flare_eval::evaluate_frame(&doc, scene, 0).expect("frame");
    let drawn = frame.shapes.first().expect("a shape");
    assert_eq!(drawn.shape.stroke().map(|s| s.width()), Some(8.0));
    let outline = drawn.shape.width_outline().expect("an outline");
    let bez = bez_path(&outline);
    assert!(
        bez.winding(vello_cpu::kurbo::Point::new(20.0, 22.0)) != 0,
        "the middle is inside the stroke"
    );
    assert!(
        bez.winding(vello_cpu::kurbo::Point::new(5.0, 24.0)) == 0,
        "the thin end is not"
    );
}
