//! An instance kept silent and one with a pivot of its own survive saving and opening; an older
//! file without them opens with neither.

use super::*;

fn with_instance(silent: bool, pivot: Option<DocumentPoint>) -> Document {
    let symbol = Symbol::new(SymbolId::new(), "Arm", Timeline::default());
    let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
        .with_silent(silent)
        .with_pivot(pivot);
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(4).expect("nonzero"),
        Content::Instance(instance),
    );
    let layer = Layer::new(LayerId::new(), "L", vec![span]).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![symbol],
    )
    .expect("document")
}

#[test]
fn a_silent_instance_and_its_pivot_survive_saving_and_opening() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("instance.flare");
    let pivot = DocumentPoint::new(3.5, -2.0).expect("finite");
    let document = with_instance(true, Some(pivot));
    save(&document, &path).expect("save");
    assert_eq!(load(&path).expect("load"), document);
    let plain = with_instance(false, None);
    save(&plain, &path).expect("save");
    assert_eq!(load(&path).expect("load"), plain);
}
