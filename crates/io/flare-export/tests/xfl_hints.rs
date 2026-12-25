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
    assert!(
        layer.contains("<MorphShape><morphSegments/><morphHintsList>"),
        "the list sits inside the MorphShape, as Animate saves it: {layer}"
    );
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

/// A shape tween as Animate saves it (Super Mario 63 files): the hints inside the frame's
/// MorphShape, after its morph cache. Reading it and writing it again keeps one MorphShape.
#[test]
fn an_animate_shape_tween_reads_its_hints_and_writes_one_morph_shape() {
    let animate = r##"<DOMDocument frameRate="24" width="100" height="100"><timelines><DOMTimeline name="S"><layers>
        <DOMLayer name="L"><frames>
          <DOMFrame index="0" duration="2" tweenType="shape" keyMode="17922">
            <MorphShape><morphSegments/><morphHintsList>
              <MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8" key="0"/>
            </morphHintsList></MorphShape>
            <elements><DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills>
              <edges><Edge fillStyle1="1" edges="!0 0|200 0|200 200|0 200|0 0"/></edges></DOMShape></elements>
          </DOMFrame>
          <DOMFrame index="2" duration="1"><elements/></DOMFrame>
        </frames></DOMLayer></layers></DOMTimeline></timelines></DOMDocument>"##;
    struct Single(String);
    impl FileSource for Single {
        fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
            Ok((name == "DOMDocument.xml").then(|| self.0.clone().into_bytes()))
        }
    }
    let imported = import_xfl(&Single(animate.to_owned())).expect("import");
    let frame = &imported.document.scenes()[0].timeline().layers()[0].spans()[0];
    assert_eq!(frame.hints().len(), 1, "{:?}", imported.diagnostics);
    // A document the import made is written back as the original, so the edited copy here
    // (same timeline, new identity) is what gets written from the model.
    let edited = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(
            SceneId::new(),
            "S",
            imported.document.scenes()[0].timeline().clone(),
        )],
        vec![],
    )
    .expect("document");
    let output = export_xfl(&edited).expect("export");
    let body = layer_file(&output.files);
    assert_eq!(body.matches("<MorphShape").count(), 1, "{body}");
    assert_eq!(body.matches("<MorphHint ").count(), 1, "{body}");
}
