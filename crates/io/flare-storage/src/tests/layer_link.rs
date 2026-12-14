use super::*;
use flare_document::LayerLink;

#[test]
fn a_layer_keeps_the_layer_it_follows_and_the_pose_it_was_linked_at() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("a.flare");
    let arm = Layer::new(LayerId::new(), "Arm", vec![]).expect("layer");
    let bind = flare_core::Transform2D::new(glamx::DAffine2::from_cols_array(&[
        -1.0, 0.0, 0.0, 1.0, 30.0, 4.5,
    ]))
    .expect("finite");
    let hand = Layer::new(LayerId::new(), "Hand", vec![])
        .expect("layer")
        .with_link(Some(LayerLink::new(arm.id(), bind)));
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![hand, arm]));
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![],
    )
    .expect("document");
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let layers = loaded.scenes()[0].timeline().layers();
    assert_eq!(layers[0].link().map(|l| l.layer()), Some(layers[1].id()));
    assert_eq!(layers[1].link(), None);
}
