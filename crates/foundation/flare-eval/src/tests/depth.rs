//! Layer depth in the picture: a layer is seen through the camera at its depth, deeper layers
//! move less when the camera pans, attached layers keep their place on screen, and the layers
//! are drawn deepest first.

use super::*;
use flare_core::DocumentPoint;
use flare_document::{Camera, FrameSpan};
use glamx::DVec2;

fn camera_layer(camera: Camera) -> Layer {
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(5).expect("nonzero"),
        Content::Camera(camera),
    );
    Layer::new(LayerId::new(), "camera", vec![span])
        .expect("layer")
        .with_camera(true)
}

fn panned(doc: &Document, dx: f64, zoom: f64) -> Camera {
    let stage = doc.stage();
    let middle = DocumentPoint::new(
        f64::from(stage.width()) / 2.0 + dx,
        f64::from(stage.height()) / 2.0,
    )
    .expect("point");
    Camera::new(middle, zoom, 0.0).expect("camera")
}

/// Where the shape of the layer at `layer` (its position in the timeline) is drawn: its
/// transform applied to the origin.
fn placed(frame: &Frame<'_>, layer: u32) -> DVec2 {
    let shape = frame
        .shapes
        .iter()
        .find(|s| s.layer == layer)
        .expect("drawn");
    shape.transform.transform_point2(DVec2::ZERO)
}

#[test]
fn a_deep_layer_moves_less_than_the_stage_when_the_camera_pans() {
    let near = shape_layer("near", 0.0, 10.0, false, true);
    let far = shape_layer("far", 0.0, 10.0, false, true).with_depth(1000.0);
    let (doc, id) = masked_scene(vec![near.clone(), far.clone()]);
    let stage_view = evaluate_frame(&doc, id, 0).expect("eval");
    let (rest_near, rest_far) = (placed(&stage_view, 1), placed(&stage_view, 2));

    let mut layers = doc.scenes()[0].timeline().layers().to_vec();
    layers.push(camera_layer(panned(&doc, 50.0, 1.0)));
    let doc = scene_with(&doc, Timeline::new(layers));
    let moved = evaluate_frame(&doc, id, 0).expect("eval");
    let shift_near = placed(&moved, 1) - rest_near;
    let shift_far = placed(&moved, 2) - rest_far;
    assert!(
        shift_near.x.abs() > 1.0,
        "the stage layer moves with the pan: {shift_near:?}"
    );
    let ratio = shift_far.x / shift_near.x;
    assert!(
        (ratio - flare_document::parallax(1000.0)).abs() < 1e-9,
        "the far layer moves by its parallax: {ratio}"
    );
}

#[test]
fn an_attached_layer_keeps_its_place_on_the_picture() {
    let hud = shape_layer("hud", 30.0, 10.0, false, true)
        .with_depth(800.0)
        .with_attached(true);
    let (doc, id) = masked_scene(vec![hud]);
    let rest = evaluate_frame(&doc, id, 0).expect("eval");
    let before = placed(&rest, 1);
    let mut layers = doc.scenes()[0].timeline().layers().to_vec();
    layers.push(camera_layer(panned(&doc, 60.0, 2.0)));
    let doc = scene_with(&doc, Timeline::new(layers));
    let moved = evaluate_frame(&doc, id, 0).expect("eval");
    assert_eq!(
        placed(&moved, 1),
        before,
        "the attached layer does not follow the camera"
    );
}

#[test]
fn a_layer_the_camera_has_passed_is_not_drawn() {
    let near_plane = shape_layer("gone", 0.0, 10.0, false, true).with_depth(-500.0);
    let stays = shape_layer("stays", 0.0, 10.0, false, true);
    let (doc, id) = masked_scene(vec![near_plane, stays]);
    let mut layers = doc.scenes()[0].timeline().layers().to_vec();
    layers.push(camera_layer(panned(&doc, 0.0, 100.0)));
    let doc = scene_with(&doc, Timeline::new(layers));
    let frame = evaluate_frame(&doc, id, 0).expect("eval");
    assert!(
        frame.shapes.iter().all(|s| s.layer != 1),
        "the passed layer is not drawn"
    );
    assert!(frame.shapes.iter().any(|s| s.layer == 2));
}

#[test]
fn deeper_layers_are_drawn_first_and_ties_keep_the_timeline_order() {
    // Index 0 is the top layer: it is drawn last unless it is deeper than the one below.
    let front = shape_layer("front", 0.0, 10.0, false, true).with_depth(800.0);
    let back = shape_layer("back", 0.0, 10.0, false, true);
    let (doc, id) = masked_scene(vec![front, back]);
    let frame = evaluate_frame_without_camera(&doc, id, 0).expect("eval");
    let order: Vec<u32> = frame.shapes.iter().map(|s| s.layer).collect();
    assert_eq!(order, [1, 2], "the deeper top layer is drawn first");

    let (doc, id) = masked_scene(vec![
        shape_layer("a", 0.0, 10.0, false, true),
        shape_layer("b", 0.0, 10.0, false, true),
    ]);
    let frame = evaluate_frame_without_camera(&doc, id, 0).expect("eval");
    let order: Vec<u32> = frame.shapes.iter().map(|s| s.layer).collect();
    assert_eq!(
        order,
        [2, 1],
        "with no depth, the bottom layer is drawn first, as before"
    );
}

#[test]
fn without_a_camera_depth_changes_the_stacking_and_not_the_place() {
    let far = shape_layer("far", 12.0, 10.0, false, true).with_depth(900.0);
    let (doc, id) = masked_scene(vec![far]);
    let frame = evaluate_frame_without_camera(&doc, id, 0).expect("eval");
    assert_eq!(
        placed(&frame, 1),
        DVec2::ZERO,
        "the stage is not moved, whatever the depth"
    );
}

/// The same document with its scene's timeline replaced.
fn scene_with(doc: &Document, timeline: Timeline) -> Document {
    let scene = doc.scenes()[0].id();
    let scenes = vec![Scene::new(scene, "S", timeline)];
    Document::new(doc.id(), doc.frame_rate(), scenes, doc.symbols().to_vec()).expect("document")
}

#[test]
fn a_level_gives_each_layer_its_own_view_for_the_publishers() {
    let near = shape_layer("near", 0.0, 10.0, false, true);
    let far = shape_layer("far", 0.0, 10.0, false, true).with_depth(1000.0);
    let (doc, _) = masked_scene(vec![near, far]);
    let mut layers = doc.scenes()[0].timeline().layers().to_vec();
    layers.push(camera_layer(panned(&doc, 50.0, 1.0)));
    let doc = scene_with(&doc, Timeline::new(layers));
    let timeline = doc.scenes()[0].timeline();
    let level = evaluate_level(&doc, timeline, 0).expect("level");
    let near_view = level.view_of(0);
    let far_view = level.view_of(1);
    assert_eq!(
        near_view, level.view,
        "the stage plane takes the camera's view"
    );
    assert_ne!(far_view, level.view, "a deep layer takes its own");
    let moved_far = far_view.transform_point2(DVec2::ZERO);
    let moved_near = near_view.transform_point2(DVec2::ZERO);
    assert!((moved_far.x / moved_near.x - flare_document::parallax(1000.0)).abs() < 1e-9);
}
