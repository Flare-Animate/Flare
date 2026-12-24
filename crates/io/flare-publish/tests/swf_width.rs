//! A stroke that varies in width in a SWF: it is published at its nominal width, and the publish
//! says so, so the taper is never lost without a word.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, ProfilePreset, Scene, Shape, Stroke, Timeline,
};
use flare_publish::{PublishOptions, publish_swf};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn movie(varying: bool) -> Document {
    let path = vec![
        PathSegment::MoveTo(point(4.0, 20.0)),
        PathSegment::LineTo(point(36.0, 20.0)),
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .expect("line")
        .with_stroke(Stroke::new(8.0, Rgba8::opaque(200, 0, 0)).expect("stroke"));
    let shape = match (varying, ProfilePreset::TaperBoth.profile()) {
        (true, Some(profile)) => shape.with_width(profile),
        _ => shape,
    };
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape))],
    )
    .expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
}

#[test]
fn a_varying_stroke_publishes_with_a_note_that_its_widths_are_not_kept() {
    let tapered = publish_swf(&movie(true), &PublishOptions::default()).expect("publish");
    let uniform = publish_swf(&movie(false), &PublishOptions::default()).expect("publish");
    assert!(
        tapered
            .diagnostics
            .iter()
            .any(|d| d.message.contains("varies in width")),
        "{:?}",
        tapered.diagnostics
    );
    assert!(
        !uniform
            .diagnostics
            .iter()
            .any(|d| d.message.contains("varies in width"))
    );
}
