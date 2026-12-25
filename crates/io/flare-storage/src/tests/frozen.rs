use super::*;
use flare_document::Frozen;

#[test]
fn a_frozen_run_keeps_its_originals_through_a_save() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("frozen.flare");
    let span = |start: u32, length: u32| {
        FrameSpan::new(
            start,
            NonZeroU32::new(length).expect("nonzero"),
            Content::Empty,
        )
    };
    let original = span(0, 3).with_tween(flare_document::Tween::Linear);
    let first = Frozen::first(vec![original], true).expect("frozen");
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![
            span(0, 1).with_frozen(Some(first)),
            span(1, 2).with_frozen(Some(Frozen::later(true))),
            span(3, 2),
        ],
    )
    .expect("layer");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document");
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let spans = loaded.scenes()[0].timeline().layers()[0].spans();
    assert_eq!(spans[0].frozen().map(|f| f.original().len()), Some(1));
    assert!(
        spans[1]
            .frozen()
            .is_some_and(|f| !f.is_first() && f.effects_drawn())
    );
    assert!(spans[2].frozen().is_none());
}
