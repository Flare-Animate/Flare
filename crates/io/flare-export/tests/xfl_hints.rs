//! Shape hints in XFL: the shape tween is written as one, and the export reports that its hints
//! are not kept, so nothing is lost without a word.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, Scene, Shape, ShapeHint, Timeline, Tween,
};
use flare_export::export_xfl;

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn document(hints: Vec<ShapeHint>) -> Document {
    let shape = |x: f64| {
        Shape::rect(ShapeId::new(), x, 0.0, 10.0, 10.0, Rgba8::opaque(200, 0, 0)).expect("rect")
    };
    let first = FrameSpan::new(
        0,
        NonZeroU32::new(2).expect("nz"),
        Content::Shape(shape(0.0)),
    )
    .with_tween(Tween::Shape)
    .with_hints(hints)
    .expect("hints on a shape tween");
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![
            first,
            FrameSpan::new(2, NonZeroU32::MIN, Content::Shape(shape(50.0))),
        ],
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
fn a_shape_tween_with_hints_is_written_and_the_hints_are_reported() {
    let hint = ShapeHint::new(pt(10.0, 5.0), pt(55.0, 10.0));
    let output = export_xfl(&document(vec![hint])).expect("export");
    let layer = output
        .files
        .iter()
        .find(|(_, body)| body.contains("<DOMLayer"))
        .expect("the layer file")
        .1
        .clone();
    assert!(layer.contains("tweenType=\"shape\""), "{layer}");
    assert!(
        output.diagnostics.iter().any(|d| d
            .message
            .contains("shape hints of this shape tween were not written")),
        "{:?}",
        output.diagnostics
    );
}

#[test]
fn a_shape_tween_without_hints_is_reported_nothing_about_them() {
    let output = export_xfl(&document(Vec::new())).expect("export");
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.message.contains("shape hints")),
        "{:?}",
        output.diagnostics
    );
}
