//! Shape hints, layer depth and the camera as Animate saves them in XFL: `<morphHintsList>` on a
//! shape tween, `frameZDepth` and `attachedToCamera` on layers, and a `layerType="camera"` layer.
#![allow(clippy::expect_used)]

use std::collections::HashMap;

use flare_document::{Content, Tween};
use flare_import::{FileSource, Imported, Severity, import_xfl};

#[derive(Default)]
struct Files(HashMap<String, String>);

impl FileSource for Files {
    fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.0.get(name).map(|s| s.clone().into_bytes()))
    }
}

const SQUARE: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills>
<edges><Edge fillStyle1="1" edges="!0 0|200 0|200 200|0 200|0 0"/></edges></DOMShape>"##;

fn import_timeline(timeline_attrs: &str, layers: &str) -> Imported {
    let xml = format!(
        r##"<DOMDocument frameRate="24" width="480" height="320"><timelines>
        <DOMTimeline name="Scene 1" {timeline_attrs}><layers>{layers}</layers></DOMTimeline>
        </timelines></DOMDocument>"##
    );
    let mut files = Files::default();
    files.0.insert("DOMDocument.xml".to_owned(), xml);
    import_xfl(&files).expect("import")
}

fn layers_of(imported: &Imported) -> &[flare_document::Layer] {
    imported.document.scenes()[0].timeline().layers()
}

fn messages(imported: &Imported) -> Vec<&str> {
    imported
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect()
}

fn hinted_frame(hints: &str) -> String {
    format!(
        r##"<DOMFrame index="0" duration="2" tweenType="shape" keyMode="22017">
        <morphHintsList>{hints}</morphHintsList>
        <elements>{SQUARE}</elements></DOMFrame>
        <DOMFrame index="2" duration="1"><elements>{SQUARE}</elements></DOMFrame>"##
    )
}

#[test]
fn a_morph_hints_list_becomes_the_shape_tween_hints_in_letter_order() {
    let hints = r##"<MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8" key="0"/>
        <MorphHint startPoint="#FFFFFB.FB, #0.00" endPoint="#0.84, #0.32" key="0"/>"##;
    let imported = import_timeline(
        "",
        &format!(
            r##"<DOMLayer name="Shape"><frames>{}</frames></DOMLayer>"##,
            hinted_frame(hints)
        ),
    );
    let span = &layers_of(&imported)[0].spans()[0];
    assert_eq!(span.tween(), Tween::Shape);
    assert!(matches!(span.content(), Content::Shape(_)));
    let hints = span.hints();
    assert_eq!(hints.len(), 2);
    assert_eq!(hints[0].start().as_vec().x, 10.0);
    assert_eq!(hints[0].start().as_vec().y, 5.0);
    assert_eq!(hints[0].end().as_vec().x, 55.0);
    assert_eq!(hints[1].start().as_vec().x, -51.45);
    assert_eq!(hints[1].end().as_vec().x, 6.6);
    assert!(
        !messages(&imported).iter().any(|m| m.contains("shape hint")),
        "{:?}",
        imported.diagnostics
    );
}

#[test]
fn a_malformed_hint_drops_the_whole_list_and_says_so() {
    let hints = r##"<MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8"/>
        <MorphHint startPoint="not a point" endPoint="#0.84, #0.32"/>"##;
    let imported = import_timeline(
        "",
        &format!(
            r##"<DOMLayer name="Shape"><frames>{}</frames></DOMLayer>"##,
            hinted_frame(hints)
        ),
    );
    let span = &layers_of(&imported)[0].spans()[0];
    assert_eq!(span.tween(), Tween::Shape, "the tween itself is kept");
    assert!(span.hints().is_empty());
    assert!(
        imported
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning
                && d.message.contains("shape hint b is malformed")),
        "{:?}",
        imported.diagnostics
    );
}

#[test]
fn more_hints_than_letters_are_refused_and_reported() {
    let one = r##"<MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8"/>"##;
    let hints = one.repeat(27);
    let imported = import_timeline(
        "",
        &format!(
            r##"<DOMLayer name="Shape"><frames>{}</frames></DOMLayer>"##,
            hinted_frame(&hints)
        ),
    );
    assert!(layers_of(&imported)[0].spans()[0].hints().is_empty());
    assert!(
        messages(&imported)
            .iter()
            .any(|m| m.contains("27 shape hints"))
    );
}

#[test]
fn a_list_on_a_frame_that_is_not_a_shape_tween_is_reported() {
    let frames = format!(
        r##"<DOMFrame index="0" duration="2"><morphHintsList>
        <MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8"/></morphHintsList>
        <elements>{SQUARE}</elements></DOMFrame>"##
    );
    let imported = import_timeline(
        "",
        &format!(r##"<DOMLayer name="Shape"><frames>{frames}</frames></DOMLayer>"##),
    );
    assert!(layers_of(&imported)[0].spans()[0].hints().is_empty());
    assert!(
        messages(&imported)
            .iter()
            .any(|m| m.contains("not a shape tween"))
    );
}

#[test]
fn frame_z_depth_is_a_motion_tween_between_keyframes_and_holds_otherwise() {
    let frames = format!(
        r##"<DOMFrame index="0" duration="71" tweenType="motion" frameZDepth="-3"><elements>{SQUARE}</elements></DOMFrame>
        <DOMFrame index="71" duration="2" tweenType="motion" frameZDepth="-39"><elements>{SQUARE}</elements></DOMFrame>"##
    );
    let imported = import_timeline(
        r#"layerDepthEnabled="true""#,
        &format!(r##"<DOMLayer name="Chairs"><frames>{frames}</frames></DOMLayer>"##),
    );
    let layer = &layers_of(&imported)[0];
    assert_eq!(layer.depth_at(0), -3.0);
    assert_eq!(layer.depth_at(71), -39.0);
    let middle = layer.depth_at(35);
    assert!(
        (middle - (-3.0 - 36.0 * 35.0 / 71.0)).abs() < 1e-9,
        "{middle}"
    );
    // The second keyframe holds its depth to its end and does not travel on.
    assert_eq!(layer.depth_at(72), -39.0);
}

#[test]
fn a_held_keyframe_keeps_its_depth_through_the_keyframe() {
    let frames = format!(
        r##"<DOMFrame index="0" duration="5" frameZDepth="20"><elements>{SQUARE}</elements></DOMFrame>
        <DOMFrame index="5" duration="1" frameZDepth="50"><elements>{SQUARE}</elements></DOMFrame>"##
    );
    let imported = import_timeline(
        r#"layerDepthEnabled="true""#,
        &format!(r##"<DOMLayer name="Held"><frames>{frames}</frames></DOMLayer>"##),
    );
    let layer = &layers_of(&imported)[0];
    assert_eq!(layer.depth_at(0), 20.0);
    assert_eq!(layer.depth_at(4), 20.0);
    assert_eq!(layer.depth_at(5), 50.0);
}

#[test]
fn layer_depth_switched_off_in_the_file_leaves_the_depths_unapplied() {
    let frames = format!(
        r##"<DOMFrame index="0" duration="2" frameZDepth="-3"><elements>{SQUARE}</elements></DOMFrame>"##
    );
    let imported = import_timeline(
        r#"layerDepthEnabled="false""#,
        &format!(r##"<DOMLayer name="Off"><frames>{frames}</frames></DOMLayer>"##),
    );
    assert_eq!(layers_of(&imported)[0].depth_at(0), 0.0);
    assert!(
        messages(&imported)
            .iter()
            .any(|m| m.contains("switched off"))
    );
}

#[test]
fn attached_to_camera_is_read_on_layers_and_folders() {
    let imported = import_timeline(
        r#"layerDepthEnabled="true""#,
        &format!(
            r##"<DOMLayer name="folder2" layerType="folder" attachedToCamera="true"/>
            <DOMLayer name="HUD" parentLayerIndex="0" attachedToCamera="true"><frames>
            <DOMFrame index="0"><elements>{SQUARE}</elements></DOMFrame></frames></DOMLayer>
            <DOMLayer name="World"><frames><DOMFrame index="0"><elements>{SQUARE}</elements></DOMFrame></frames></DOMLayer>"##
        ),
    );
    let layers = layers_of(&imported);
    let hud = layers.iter().find(|l| l.name() == "HUD").expect("HUD");
    assert!(hud.is_attached());
    let world = layers.iter().find(|l| l.name() == "World").expect("World");
    assert!(!world.is_attached());
}

const CAMERA_LAYER: &str = r##"<DOMLayer name="Camera" color="#0099FF" layerType="camera"><frames>
    <DOMFrame index="0" duration="10" tweenType="motion" keyMode="9728"><elements>
      <DOMSymbolInstance libraryItemName="__Camera__" name="___camera___instance" isVisible="false">
        <matrix><Matrix a="0.5" d="0.5" tx="240" ty="160"/></matrix>
        <transformationPoint><Point x="0.1" y="0.15"/></transformationPoint>
      </DOMSymbolInstance></elements></DOMFrame>
    <DOMFrame index="10" duration="2" keyMode="9728"><elements>
      <DOMSymbolInstance libraryItemName="__Camera__" name="___camera___instance" isVisible="false">
        <matrix><Matrix a="0" b="1" c="-1" d="0" tx="100" ty="80"/></matrix>
      </DOMSymbolInstance></elements></DOMFrame>
    </frames></DOMLayer>"##;

#[test]
fn the_camera_layer_reads_zoom_turn_and_place_from_each_keyframe() {
    let imported = import_timeline(
        r#"cameraLayerEnabled="true" layerDepthEnabled="true""#,
        &format!(
            "{CAMERA_LAYER}<DOMLayer name=\"L\"><frames><DOMFrame index=\"0\"><elements>{SQUARE}</elements></DOMFrame></frames></DOMLayer>"
        ),
    );
    let layers = layers_of(&imported);
    let camera = layers
        .iter()
        .find(|l| l.is_camera())
        .expect("a camera layer");
    let spans = camera.spans();
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].tween(), Tween::Linear);
    let Content::Camera(first) = spans[0].content() else {
        panic!("a camera keyframe");
    };
    // Scale one half is zoom two, centred on (240, 160), not turned.
    assert!((first.zoom() - 2.0).abs() < 1e-9);
    assert!((first.center().as_vec().x - 240.0).abs() < 1e-9);
    assert!(first.rotation().abs() < 1e-9);
    let Content::Camera(second) = spans[1].content() else {
        panic!("a camera keyframe");
    };
    // b = 1, c = -1 is a quarter turn of the matrix, and zoom one.
    assert!((second.rotation() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert!((second.zoom() - 1.0).abs() < 1e-9);
    assert!(
        !messages(&imported).iter().any(|m| m.contains("camera")),
        "{:?}",
        imported.diagnostics
    );
}

#[test]
fn a_camera_switched_off_in_the_file_is_not_imported() {
    let imported = import_timeline(r#"cameraLayerEnabled="false""#, CAMERA_LAYER);
    assert!(!layers_of(&imported).iter().any(|l| l.is_camera()));
    assert!(
        messages(&imported)
            .iter()
            .any(|m| m.contains("switched off"))
    );
}

#[test]
fn a_second_camera_layer_is_refused_and_reported() {
    let imported = import_timeline("", &format!("{CAMERA_LAYER}{CAMERA_LAYER}"));
    assert_eq!(
        layers_of(&imported)
            .iter()
            .filter(|l| l.is_camera())
            .count(),
        1
    );
    assert!(
        messages(&imported)
            .iter()
            .any(|m| m.contains("second camera layer"))
    );
}

#[test]
fn a_list_inside_the_morph_shape_is_read_and_the_morph_cache_is_not_kept() {
    // The layout of Animate's saved files: the list inside the frame's MorphShape, after its cache.
    let frames = format!(
        r##"<DOMFrame index="0" duration="2" tweenType="shape" keyMode="17922">
        <MorphShape><morphSegments/><morphHintsList>
        <MorphHint startPoint="#0.C8, #0.64" endPoint="#4.4C, #0.C8" key="0"/></morphHintsList></MorphShape>
        <elements>{SQUARE}</elements></DOMFrame>
        <DOMFrame index="2" duration="1"><elements>{SQUARE}</elements></DOMFrame>"##
    );
    let imported = import_timeline(
        "",
        &format!(r#"<DOMLayer name="Shape"><frames>{frames}</frames></DOMLayer>"#),
    );
    let span = &layers_of(&imported)[0].spans()[0];
    assert_eq!(span.hints().len(), 1);
    assert!(
        !messages(&imported).iter().any(|m| m.contains("MorphShape")),
        "the cache of a shape tween is rebuilt, not kept as source: {:?}",
        imported.diagnostics
    );
}
