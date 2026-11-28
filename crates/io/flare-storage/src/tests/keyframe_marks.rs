use super::*;
use flare_core::Rgba8;

#[test]
fn a_keyframe_keeps_its_mark_and_an_unmarked_one_stays_unmarked() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("marks.flare");
    let red = Rgba8::opaque(0xE5, 0x48, 0x4D);
    let span = |start: u32, mark: Option<Rgba8>| {
        FrameSpan::new(start, NonZeroU32::new(3).expect("nonzero"), Content::Empty).with_mark(mark)
    };
    let layer =
        Layer::new(LayerId::new(), "L", vec![span(0, Some(red)), span(3, None)]).expect("layer");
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
    let marks: Vec<_> = loaded.scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(FrameSpan::mark)
        .collect();
    assert_eq!(marks, vec![Some(red), None]);
}
