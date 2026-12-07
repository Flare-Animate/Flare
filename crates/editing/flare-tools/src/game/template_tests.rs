#![allow(clippy::expect_used)]

use super::*;
use flare_core::{DocumentId, FrameRate, LayerId, SceneId};
use flare_document::{Layer, Scene, Timeline};
use flare_history::EditorSession;

fn session() -> EditorSession {
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    EditorSession::new(document)
}

#[test]
fn every_template_is_one_valid_undoable_batch_that_runs() {
    let mut s = session();
    for (index, template) in Template::ALL.into_iter().enumerate() {
        let (id, commands) = add_from_template(
            s.document(),
            template,
            template.name(),
            10.0 * index as f64,
            5.0,
            None,
        )
        .expect("template");
        s.apply(commands).expect("applies");
        let item = items(s.document().game().expect("game"))
            .into_iter()
            .find(|i| i.id == id)
            .expect("drawn in the scene");
        assert_eq!(item.y, 5.0, "{template:?} is where it was put");
    }
    let run = run(s.document(), 60.0, 30, Some("right;")).expect("run");
    assert_eq!(run.frames, 30);
    let count = s.document().game().expect("game").len();
    assert_eq!(count, Template::ALL.len());
    assert!(s.undo());
    assert_eq!(s.document().game().expect("game").len(), count - 1);
}

#[test]
fn names_round_trip_and_bad_input_is_refused() {
    for template in Template::ALL {
        assert_eq!(Template::parse(template.name()), Some(template));
    }
    assert_eq!(Template::parse("dragon"), None);
    let s = session();
    assert!(add_from_template(s.document(), Template::Ball, "", 0.0, 0.0, None).is_err());
    let (_, commands) =
        add_from_template(s.document(), Template::Ball, "far", 1.0e12, 0.0, None).expect("batch");
    let mut s = s;
    assert!(s.apply(commands).is_err(), "outside the coordinate limit");
    assert!(s.document().game().is_none(), "and nothing changed");
}
