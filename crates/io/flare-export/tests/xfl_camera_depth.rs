//! The camera layer, layer depth and attachment to the camera in XFL: written as Animate's
//! `layerType="camera"`, `frameZDepth` and `attachedToCamera`, and read back the same.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Camera, Content, DepthKey, Document, FrameSpan, Layer, Scene, Shape, Timeline, Tween,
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

fn span(start: u32, duration: u32, content: Content) -> FrameSpan {
    FrameSpan::new(start, NonZeroU32::new(duration).expect("nz"), content)
}

fn shape(x: f64) -> Content {
    Content::Shape(
        Shape::rect(ShapeId::new(), x, 0.0, 10.0, 10.0, Rgba8::opaque(200, 0, 0)).expect("rect"),
    )
}

fn camera(x: f64, y: f64, zoom: f64, rotation: f64) -> Camera {
    Camera::new(DocumentPoint::new(x, y).expect("finite"), zoom, rotation).expect("camera")
}

fn layer(name: &str, spans: Vec<FrameSpan>) -> Layer {
    Layer::new(LayerId::new(), name, spans).expect("layer")
}

/// A scene with a camera that zooms and turns across a motion tween, and two layers: one at a
/// depth of 120 px, one attached to the camera.
fn scene_with_camera_and_depth() -> Document {
    let camera_layer = layer(
        "Camera",
        vec![
            span(0, 10, Content::Camera(camera(100.0, 50.0, 2.0, 0.3))).with_tween(Tween::Linear),
            span(10, 2, Content::Camera(camera(240.0, 160.0, 1.0, 0.0))),
        ],
    )
    .with_camera(true);
    let back = layer("Back", vec![span(0, 12, shape(0.0))]).with_depth(120.0);
    let hud = layer("HUD", vec![span(0, 12, shape(30.0))]).with_attached(true);
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(
            SceneId::new(),
            "S",
            Timeline::new(vec![camera_layer, back, hud]),
        )],
        vec![],
    )
    .expect("document")
}

fn file<'a>(files: &'a [(String, String)], marker: &str) -> &'a str {
    files
        .iter()
        .find(|(_, body)| body.contains(marker))
        .map(|(_, body)| body.as_str())
        .expect("a file with the marker")
}

#[test]
fn the_camera_is_written_as_a_camera_layer_of_camera_instances() {
    let output = export_xfl(&scene_with_camera_and_depth()).expect("export");
    let body = file(&output.files, "<DOMTimeline");
    assert!(body.contains(r#"cameraLayerEnabled="true""#), "{body}");
    assert!(body.contains(r#"layerType="camera""#), "{body}");
    assert!(body.contains(r#"libraryItemName="__Camera__""#), "{body}");
    // Zoom 2 is a scale of one half, and the turn of 0.3 rad is the rotation of the matrix.
    assert!(body.contains(r#"a="0.4776"#), "{body}");
    assert!(body.contains(r#"tx="100" ty="50""#), "{body}");
}

#[test]
fn the_camera_reads_back_with_its_zoom_turn_and_place() {
    let output = export_xfl(&scene_with_camera_and_depth()).expect("export");
    let imported = import_xfl(&Mem(output.files.clone())).expect("re-import");
    let layers = imported.document.scenes()[0].timeline().layers();
    let camera_layer = layers
        .iter()
        .find(|l| l.is_camera())
        .expect("a camera layer");
    let spans = camera_layer.spans();
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].tween(), Tween::Linear);
    let Content::Camera(first) = spans[0].content() else {
        panic!("a camera keyframe");
    };
    assert!((first.zoom() - 2.0).abs() < 1e-9, "{}", first.zoom());
    assert!(
        (first.rotation() - 0.3).abs() < 1e-9,
        "{}",
        first.rotation()
    );
    assert!((first.center().as_vec().x - 100.0).abs() < 1e-9);
    assert!((first.center().as_vec().y - 50.0).abs() < 1e-9);
    let Content::Camera(second) = spans[1].content() else {
        panic!("a camera keyframe");
    };
    assert!((second.zoom() - 1.0).abs() < 1e-9);
    assert!((second.center().as_vec().x - 240.0).abs() < 1e-9);
}

#[test]
fn depth_and_attachment_read_back_and_the_flags_are_written() {
    let output = export_xfl(&scene_with_camera_and_depth()).expect("export");
    let body = file(&output.files, "<DOMTimeline");
    assert!(body.contains(r#"layerDepthEnabled="true""#), "{body}");
    assert!(body.contains(r#"frameZDepth="120""#), "{body}");
    assert!(body.contains(r#"attachedToCamera="true""#), "{body}");

    let imported = import_xfl(&Mem(output.files.clone())).expect("re-import");
    let layers = imported.document.scenes()[0].timeline().layers();
    let back = layers.iter().find(|l| l.name() == "Back").expect("Back");
    assert_eq!(back.depth_at(0), 120.0);
    assert_eq!(back.depth_at(11), 120.0);
    assert!(!back.is_attached());
    let hud = layers.iter().find(|l| l.name() == "HUD").expect("HUD");
    assert!(hud.is_attached());
    assert_eq!(hud.depth_at(0), 0.0);
}

#[test]
fn a_depth_change_inside_a_keyframe_is_reported_not_silently_written() {
    // Depth moves between two frames of one held keyframe: Animate holds a keyframe's depth.
    let moving = layer("Moving", vec![span(0, 12, shape(0.0))])
        .with_depth_keys(vec![DepthKey::new(0, 0.0), DepthKey::new(6, 80.0)])
        .expect("keys");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![moving]))],
        vec![],
    )
    .expect("document");
    let output = export_xfl(&document).expect("export");
    assert!(
        output
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning
                && d.message
                    .contains("inside a keyframe that is not a motion tween")),
        "{:?}",
        output.diagnostics
    );
}

#[test]
fn a_timeline_without_a_camera_depth_or_attachment_is_written_as_before() {
    let plain = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(
            SceneId::new(),
            "S",
            Timeline::new(vec![layer("L", vec![span(0, 1, shape(0.0))])]),
        )],
        vec![],
    )
    .expect("document");
    let output = export_xfl(&plain).expect("export");
    let body = file(&output.files, "<DOMTimeline");
    for word in [
        "cameraLayerEnabled",
        "layerDepthEnabled",
        "frameZDepth",
        "attachedToCamera",
        "layerType=\"camera\"",
    ] {
        assert!(!body.contains(word), "{word} in {body}");
    }
}
