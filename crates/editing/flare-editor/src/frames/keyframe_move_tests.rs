#![allow(clippy::expect_used)]

use flare_core::{DocumentId, FrameRate, LayerId, Rgba8};
use flare_document::{Document, Scene, Timeline};
use flare_history::EditorSession;

use super::*;

fn drawn(start: u32, duration: u32, tag: u8) -> FrameSpan {
    let fill = Rgba8::opaque(tag, 0, 0);
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, fill).expect("rect");
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Shape(shape),
    )
}

fn session(spans: Vec<FrameSpan>) -> (EditorSession, SceneId) {
    let scene = SceneId::new();
    let layer = Layer::new(LayerId::new(), "L", spans).expect("layer");
    let rate = FrameRate::new(24, 1).expect("rate");
    let scenes = vec![Scene::new(scene, "S", Timeline::new(vec![layer]))];
    let doc = Document::new(DocumentId::new(), rate, scenes, vec![]).expect("doc");
    (EditorSession::new(doc), scene)
}

fn the_layer(s: &EditorSession) -> Layer {
    s.document().scenes()[0].timeline().layers()[0].clone()
}

fn spans(s: &EditorSession) -> Vec<(u32, u32, u8)> {
    the_layer(s)
        .spans()
        .iter()
        .map(|x| {
            let tag = match x.content() {
                Content::Shape(shape) => shape.fill().r,
                _ => 0,
            };
            (x.start(), x.duration().get(), tag)
        })
        .collect()
}

fn moved(s: &mut EditorSession, scene: SceneId, start: u32, to: u32) {
    let commands = move_keyframe(scene, &the_layer(s), start, to).expect("it moves");
    s.apply(commands).expect("valid");
}

#[test]
fn a_keyframe_moved_within_its_frames_keeps_its_end_and_the_one_before_holds_up_to_it() {
    // A: 0..5, B: 5..8, C: 8..9.
    let (mut s, scene) = session(vec![drawn(0, 5, 10), drawn(5, 3, 20), drawn(8, 1, 30)]);
    moved(&mut s, scene, 5, 7);
    assert_eq!(
        spans(&s),
        [(0, 7, 10), (7, 1, 20), (8, 1, 30)],
        "no gap opens"
    );
    assert_eq!(s.undo_labels().count(), 1);
    s.undo();
    // Back over the frames of the keyframe before: that one gives them up.
    moved(&mut s, scene, 5, 2);
    assert_eq!(spans(&s), [(0, 2, 10), (2, 6, 20), (8, 1, 30)]);
}

#[test]
fn a_keyframe_moved_farther_replaces_what_it_lands_on_and_the_one_before_fills_its_place() {
    // A: 0..5, B: 5..6, then empty frames, C: 10..12.
    let (mut s, scene) = session(vec![drawn(0, 5, 10), drawn(5, 1, 20), drawn(10, 2, 30)]);
    moved(&mut s, scene, 5, 8);
    assert_eq!(
        spans(&s),
        [(0, 6, 10), (8, 1, 20), (10, 2, 30)],
        "only its old frame is filled"
    );
    s.undo();
    moved(&mut s, scene, 5, 10);
    assert_eq!(
        spans(&s),
        [(0, 6, 10), (10, 1, 20), (11, 1, 30)],
        "lands on C's first frame"
    );
    // The first keyframe has none before it: the frames it leaves stay empty.
    s.undo();
    moved(&mut s, scene, 0, 1);
    assert_eq!(spans(&s), [(1, 4, 10), (5, 1, 20), (10, 2, 30)]);
    assert!(move_keyframe(scene, &the_layer(&s), 1, 1).is_none());
    assert!(
        move_keyframe(scene, &the_layer(&s), 3, 4).is_none(),
        "no keyframe at 3"
    );
}
