//! Layer depth in the saved file: the depth, its keys and the attachment are kept, and a file
//! from before depth existed opens with every layer on the stage plane.

use super::records::{edit_values, set_key};
use super::*;
use flare_document::DepthKey;

fn document_of(layers: Vec<Layer>) -> Document {
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(layers));
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![],
    )
    .expect("document")
}

#[test]
fn depth_keys_and_attachment_are_kept_through_a_save() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("a.flare");
    let deep = Layer::new(LayerId::new(), "Sky", vec![])
        .expect("layer")
        .with_depth(900.0)
        .with_depth_keys(vec![DepthKey::new(0, 0.0), DepthKey::new(12, 900.0)])
        .expect("keys");
    let hud = Layer::new(LayerId::new(), "Title", vec![])
        .expect("layer")
        .with_attached(true);
    let document = document_of(vec![deep, hud]);
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let layers = loaded.scenes()[0].timeline().layers();
    assert_eq!(layers[0].depth_at(6), 450.0);
    assert!(layers[1].is_attached());
}

#[test]
fn a_file_from_before_depth_opens_with_every_layer_on_the_stage_plane() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("a.flare");
    let layer = Layer::new(LayerId::new(), "Ink", vec![]).expect("layer");
    // A layer with no depth writes none of the fields, as a file from before depth does.
    save(&document_of(vec![layer]), &path).expect("save");
    let loaded = load(&path).expect("a layer without depth fields loads");
    let layer = &loaded.scenes()[0].timeline().layers()[0];
    assert_eq!(layer.depth(), 0.0);
    assert!(layer.depth_keys().is_empty());
    assert!(!layer.is_attached());
}

#[test]
fn a_depth_key_out_of_order_is_a_damaged_file() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("a.flare");
    let layer = Layer::new(LayerId::new(), "L", vec![])
        .expect("layer")
        .with_depth_keys(vec![DepthKey::new(1, 10.0), DepthKey::new(2, 20.0)])
        .expect("keys");
    save(&document_of(vec![layer]), &path).expect("save");
    edit_values(&path, &["scene"], |v| {
        set_key(
            v,
            "depth_keys",
            &serde_json::json!([{"frame": 2, "depth": 20.0}, {"frame": 2, "depth": 5.0}]),
        );
    });
    assert!(matches!(load(&path), Err(StorageError::Corrupt(_))));
}
