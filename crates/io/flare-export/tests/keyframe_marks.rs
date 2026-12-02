//! XFL has no color marks on keyframes: an export says so for each layer that has them, and says
//! nothing for a layer without.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, FrameRate, LayerId, SceneId};
use flare_document::{Content, Document, FrameSpan, KEYFRAME_MARKS, Layer, Scene, Timeline};

#[test]
fn a_layer_with_marked_keyframes_is_reported_and_one_without_is_not() {
    let span = |start: u32, marked: bool| {
        FrameSpan::new(start, NonZeroU32::MIN, Content::Empty)
            .with_mark(marked.then_some(KEYFRAME_MARKS[2].1))
    };
    let layers = vec![
        Layer::new(LayerId::new(), "Keys", vec![span(0, true), span(1, true)]).expect("layer"),
        Layer::new(LayerId::new(), "Plain", vec![span(0, false)]).expect("layer"),
    ];
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(layers));
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![],
    )
    .expect("document");
    let notes: Vec<_> = flare_export::export_xfl(&document)
        .expect("export")
        .diagnostics
        .into_iter()
        .filter(|d| d.message.contains("marked with a color"))
        .collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].message.starts_with("2 keyframe(s)"), "{notes:?}");
    assert!(notes[0].location.contains("Keys"), "{notes:?}");
}
