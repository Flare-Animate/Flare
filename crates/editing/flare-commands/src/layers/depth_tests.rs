#![allow(clippy::expect_used)]

use super::*;
use crate::apply_all;
use flare_core::{DocumentId, FrameRate};
use flare_document::{Scene, Timeline};

fn layer(name: &str) -> Layer {
    Layer::new(LayerId::new(), name, vec![]).expect("layer")
}

fn build(layers: Vec<Layer>) -> (Document, SceneId) {
    let scene = SceneId::new();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(layers))],
        vec![],
    )
    .expect("document");
    (document, scene)
}

fn applied(document: &Document, commands: Vec<Command>) -> Document {
    apply_all(document, commands)
        .expect("valid")
        .expect("something changed")
}

fn first(document: &Document) -> &Layer {
    &document.scenes()[0].timeline().layers()[0]
}

#[test]
fn a_layer_depth_is_set_and_kept_in_range() {
    let a = layer("A");
    let id = a.id();
    let (document, scene) = build(vec![a]);
    let set = applied(
        &document,
        set_depth(&document, scene, id, 250.0).expect("commands"),
    );
    assert_eq!(first(&set).depth(), 250.0);
    let far = applied(&set, set_depth(&set, scene, id, 1.0e9).expect("commands"));
    assert_eq!(first(&far).depth(), flare_document::MAX_DEPTH);
}

#[test]
fn keys_tween_and_the_first_key_away_from_the_start_keys_the_old_depth_at_frame_zero() {
    let a = layer("A").with_depth(120.0);
    let id = a.id();
    let (document, scene) = build(vec![a]);
    let keyed = applied(
        &document,
        key_depth(&document, scene, id, 10, 600.0).expect("commands"),
    );
    let keys = first(&keyed).depth_keys();
    assert_eq!(keys.iter().map(|k| k.frame()).collect::<Vec<_>>(), [0, 10]);
    assert_eq!(first(&keyed).depth_at(0), 120.0, "the past does not change");
    assert_eq!(first(&keyed).depth_at(5), 360.0, "tweens between the keys");
    assert_eq!(first(&keyed).depth_at(30), 600.0);
}

#[test]
fn a_key_on_an_existing_frame_replaces_it_and_keys_stay_sorted() {
    let a = layer("A");
    let id = a.id();
    let (document, scene) = build(vec![a]);
    let one = applied(
        &document,
        key_depth(&document, scene, id, 8, 100.0).expect("c"),
    );
    let two = applied(&one, key_depth(&one, scene, id, 3, 50.0).expect("c"));
    let three = applied(&two, key_depth(&two, scene, id, 8, 200.0).expect("c"));
    let frames: Vec<(u32, f64)> = first(&three)
        .depth_keys()
        .iter()
        .map(|k| (k.frame(), k.depth()))
        .collect();
    assert_eq!(frames, [(0, 0.0), (3, 50.0), (8, 200.0)]);
}

#[test]
fn a_depth_without_a_frame_is_refused_while_keys_decide_the_depth() {
    let a = layer("A");
    let id = a.id();
    let (document, scene) = build(vec![a]);
    let keyed = applied(
        &document,
        key_depth(&document, scene, id, 4, 90.0).expect("c"),
    );
    assert!(matches!(
        set_depth(&keyed, scene, id, 5.0),
        Err(LayerRefusal::Invalid(_))
    ));
}

#[test]
fn removing_the_last_key_keeps_the_depth_it_held_so_nothing_jumps() {
    let a = layer("A");
    let id = a.id();
    let (document, scene) = build(vec![a]);
    let one = applied(
        &document,
        key_depth(&document, scene, id, 4, 90.0).expect("c"),
    );
    let two = applied(&one, key_depth(&one, scene, id, 9, 300.0).expect("c"));
    assert_eq!(first(&two).depth_at(4), 90.0);
    let kept = applied(&two, remove_depth_key(&two, scene, id, 9).expect("c"));
    assert_eq!(
        first(&kept).depth_keys().len(),
        2,
        "frame 0 and frame 4 remain"
    );
    assert_eq!(
        remove_depth_key(&kept, scene, id, 99),
        Err(LayerRefusal::Invalid("there is no depth key on this frame"))
    );
    let cleared = applied(&kept, clear_depth_keys(&kept, scene, id, 2).expect("c"));
    assert!(first(&cleared).depth_keys().is_empty());
    assert_eq!(
        first(&cleared).depth(),
        45.0,
        "the depth at frame 2 (halfway from 0 to 90)"
    );
    assert_eq!(first(&cleared).depth_at(2), 45.0, "and nothing jumps");
}

#[test]
fn camera_folder_guide_and_mask_layers_have_no_depth() {
    let camera = layer("Camera").with_camera(true);
    let folder = layer("Folder").with_folder(true);
    let guide = layer("Guide").with_guide(true);
    let mask = layer("Mask").with_mask(true);
    let cases = [camera, folder, guide, mask];
    for layer in cases {
        let id = layer.id();
        let (document, scene) = build(vec![layer]);
        assert!(matches!(
            set_depth(&document, scene, id, 10.0),
            Err(LayerRefusal::Invalid(_))
        ));
        assert!(matches!(
            key_depth(&document, scene, id, 1, 10.0),
            Err(LayerRefusal::Invalid(_))
        ));
    }
}

#[test]
fn attaching_is_a_change_only_when_it_differs_and_undoes_to_the_same_document() {
    let a = layer("HUD");
    let id = a.id();
    let (document, scene) = build(vec![a]);
    assert!(
        set_attached(&document, scene, id, false)
            .expect("c")
            .is_empty()
    );
    let on = applied(
        &document,
        set_attached(&document, scene, id, true).expect("c"),
    );
    assert!(first(&on).is_attached());
    assert_eq!(
        set_attached(&document, scene, LayerId::new(), true),
        Err(LayerRefusal::NoSuchLayer)
    );
}
