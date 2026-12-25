//! Shape hints in XFL: a shape tween's hints are written as Animate's `<morphHintsList>` on the
//! keyframe that starts it, and read back as the same hints.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, Scene, Shape, ShapeHint, Timeline, Tween,
};
use flare_export::{Severity, export_xfl};
use flare_import::{FileSource, import_xfl};

struct Mem(Vec<(String, String)>);

impl FileSource for Mem {
    fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self
            .0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, body)| body.clone().into_bytes()))
    }
}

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

fn layer_file(files: &[(String, String)]) -> String {
    files
        .iter()
        .find(|(_, body)| body.contains("<DOMLayer"))
        .expect("the layer file")
        .1
        .clone()
}

#[test]
fn hints_are_written_as_a_morph_hints_list_on_the_tween_keyframe_and_read_back() {
    let hints = vec![
        ShapeHint::new(pt(10.0, 5.0), pt(55.0, 10.0)),
        ShapeHint::new(pt(-51.45, 0.0), pt(6.6, 2.5)),
    ];
    let output = export_xfl(&document(hints.clone())).expect("export");
    let layer = layer_file(&output.files);
    assert!(layer.contains("tweenType=\"shape\""), "{layer}");
    let list = layer.find("<morphHintsList>").expect("the list");
    let elements = layer.find("<elements>").expect("the elements");
    assert!(list < elements, "the list comes before the frame's shapes");
    assert_eq!(layer.matches("<MorphHint ").count(), 2, "{layer}");
    assert!(layer.contains(r##"startPoint="#0.C8, #0.64""##), "{layer}");
    assert!(
        layer.contains(r##"startPoint="#FFFFFB.FB, #0.00""##),
        "{layer}"
    );

    let imported = import_xfl(&Mem(output.files.clone())).expect("re-import");
    let frame = &imported.document.scenes()[0].timeline().layers()[0].spans()[0];
    assert_eq!(frame.tween(), Tween::Shape);
    assert_eq!(frame.hints(), hints.as_slice());
    assert!(
        !imported
            .diagnostics
            .iter()
            .any(|d| d.message.contains("shape hint")),
        "{:?}",
        imported.diagnostics
    );
}

#[test]
fn a_shape_tween_without_hints_writes_no_list_and_reports_nothing_about_them() {
    let output = export_xfl(&document(Vec::new())).expect("export");
    assert!(!layer_file(&output.files).contains("morphHintsList"));
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.message.contains("shape hints")),
        "{:?}",
        output.diagnostics
    );
}

#[test]
fn no_hint_is_reported_as_not_written_any_more() {
    let output =
        export_xfl(&document(vec![ShapeHint::new(pt(1.0, 1.0), pt(2.0, 2.0))])).expect("export");
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning && d.message.contains("not written")),
        "{:?}",
        output.diagnostics
    );
}
