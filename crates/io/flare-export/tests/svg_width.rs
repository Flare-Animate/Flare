//! A stroke that varies in width in SVG: SVG cannot vary a stroke, so it is written as the outline
//! it is drawn as, filled in the stroke's colour, and a uniform stroke is written as it was.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, ProfilePreset, Scene, Shape, Stroke, Timeline,
};
use flare_export::svg::frame_svg;

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn svg_of(shape: Shape) -> String {
    let scene = SceneId::new();
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape))],
    )
    .expect("layer");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document");
    let frame = flare_eval::evaluate_frame(&document, scene, 0).expect("frame");
    frame_svg(&frame, 40, 40, Rgba8::TRANSPARENT)
        .expect("svg")
        .text
}

fn line(profile: Option<flare_document::WidthProfile>) -> Shape {
    let path = vec![
        PathSegment::MoveTo(point(4.0, 20.0)),
        PathSegment::LineTo(point(36.0, 20.0)),
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .expect("line")
        .with_stroke(Stroke::new(8.0, Rgba8::opaque(255, 0, 0)).expect("stroke"));
    match profile {
        Some(profile) => shape.with_width(profile),
        None => shape,
    }
}

#[test]
fn a_varying_stroke_is_a_filled_outline_in_its_colour() {
    let text = svg_of(line(ProfilePreset::TaperBoth.profile()));
    assert!(!text.contains("stroke-width"), "no stroke to vary: {text}");
    assert_eq!(
        text.matches("<path ").count(),
        2,
        "the shape, then its outline: {text}"
    );
    assert!(
        text.contains("fill=\"#ff0000\""),
        "the outline is in the stroke's colour: {text}"
    );
}

#[test]
fn a_uniform_stroke_is_written_as_a_stroke() {
    let text = svg_of(line(None));
    assert!(text.contains("stroke-width=\"8\""), "{text}");
    assert_eq!(text.matches("<path ").count(), 1, "{text}");
}
