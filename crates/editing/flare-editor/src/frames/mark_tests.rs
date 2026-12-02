#![allow(clippy::expect_used)]

use flare_core::{DocumentId, FrameRate, LayerId, Rgba8};
use flare_document::{Document, KEYFRAME_MARKS, Scene, Timeline};
use flare_history::EditorSession;

use super::*;

fn session(spans: Vec<FrameSpan>) -> (EditorSession, SceneId) {
    let scene = SceneId::new();
    let layer = Layer::new(LayerId::new(), "L", spans).expect("layer");
    let scene_value = Scene::new(scene, "S", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let doc = Document::new(DocumentId::new(), rate, vec![scene_value], vec![]).expect("doc");
    (EditorSession::new(doc), scene)
}

fn span(start: u32, duration: u32) -> FrameSpan {
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Empty,
    )
}

fn layer(s: &EditorSession) -> &Layer {
    &s.document().scenes()[0].timeline().layers()[0]
}

fn marks(s: &EditorSession) -> Vec<Option<Rgba8>> {
    layer(s).spans().iter().map(FrameSpan::mark).collect()
}

const RED: Rgba8 = KEYFRAME_MARKS[0].1;
const BLUE: Rgba8 = KEYFRAME_MARKS[5].1;

#[test]
fn a_frame_marks_the_keyframe_holding_it_and_a_range_every_keyframe_it_touches() {
    let (mut s, scene) = session(vec![span(0, 5), span(5, 5), span(10, 5)]);
    let commands = mark_keyframes(scene, layer(&s), 7, 7, Some(RED)).expect("marks");
    s.apply(commands).expect("applies");
    assert_eq!(marks(&s), vec![None, Some(RED), None]);
    let commands = mark_keyframes(scene, layer(&s), 3, 11, Some(BLUE)).expect("marks");
    s.apply(commands).expect("applies");
    assert_eq!(marks(&s), vec![Some(BLUE); 3]);
    s.undo();
    assert_eq!(marks(&s), vec![None, Some(RED), None], "one undo step");
}

#[test]
fn none_takes_marks_off_and_a_change_to_nothing_is_none() {
    let (mut s, scene) = session(vec![span(0, 5).with_mark(Some(RED)), span(5, 5)]);
    assert!(
        mark_keyframes(scene, layer(&s), 0, 0, Some(RED)).is_none(),
        "marked so already"
    );
    assert!(
        mark_keyframes(scene, layer(&s), 20, 30, Some(RED)).is_none(),
        "no keyframe there"
    );
    assert!(
        mark_keyframes(scene, layer(&s), 4, 1, Some(RED)).is_none(),
        "backwards"
    );
    let commands = mark_keyframes(scene, layer(&s), 0, 9, None).expect("unmarks");
    assert_eq!(commands.len(), 1, "only the marked one changes");
    s.apply(commands).expect("applies");
    assert_eq!(marks(&s), vec![None, None]);
}

#[test]
fn a_mark_moves_and_copies_with_its_keyframe_but_a_new_keyframe_starts_unmarked() {
    let (mut s, scene) = session(vec![span(0, 10).with_mark(Some(RED))]);
    let commands = insert_keyframe(scene, layer(&s), 4).expect("splits");
    s.apply(commands).expect("applies");
    assert_eq!(marks(&s), vec![Some(RED), None]);
    let commands = insert_frame(scene, layer(&s), 1).expect("grows");
    s.apply(commands).expect("applies");
    assert_eq!(marks(&s), vec![Some(RED), None], "retimed, still marked");
    let commands = convert_to_keyframes(scene, layer(&s), 0).expect("converts");
    s.apply(commands).expect("applies");
    let spans = marks(&s);
    assert_eq!(spans[0], Some(RED));
    assert!(spans[1..].iter().all(Option::is_none));
}

#[test]
fn marking_a_frame_no_span_starts_at_is_refused_and_changes_nothing() {
    let (mut s, scene) = session(vec![span(0, 5)]);
    let wrong = vec![Command::SetKeyframeMark {
        scene,
        layer: layer(&s).id(),
        start: 3,
        mark: Some(RED),
    }];
    assert!(s.apply(wrong).is_err());
    assert_eq!(marks(&s), vec![None]);
}
