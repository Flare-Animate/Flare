#![allow(clippy::expect_used)]

use super::*;
use flare_core::{DocumentId, FrameRate, LayerId, SceneId};
use flare_document::{Layer, Scene, Timeline};
use flare_game::{ComponentKind, Script};
use flare_history::EditorSession;

fn session_with_hero() -> (EditorSession, EntityId) {
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    let mut s = EditorSession::new(document);
    let (id, commands) = add_entity(s.document(), "Hero", None).expect("add");
    s.apply(commands).expect("apply");
    s.apply(set_component(id, "transform", &[]).expect("t"))
        .expect("apply");
    (s, id)
}

#[test]
fn every_default_component_comes_back_from_its_fields_unchanged() {
    for kind in ComponentKind::ALL {
        let component = if kind == ComponentKind::Script {
            Component::Script(Script {
                name: "main".to_owned(),
            })
        } else {
            Component::parse(kind.name(), &[]).expect("default")
        };
        let fields = fields_of(&component);
        assert!(!fields.is_empty(), "{kind} shows fields");
        let back = from_fields(kind, &fields).expect("parse");
        assert_eq!(back, component, "{kind} round-trips");
    }
}

#[test]
fn a_field_is_set_in_one_undo_step_and_a_bad_value_changes_nothing() {
    let (mut s, id) = session_with_hero();
    let body = [("kind", "dynamic")]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .to_vec();
    s.apply(set_component(id, "body", &body).expect("body"))
        .expect("apply");
    let game = |s: &EditorSession| s.document().game().expect("game").clone();
    let commands = set_field(&game(&s), id, ComponentKind::Body, "kind", "static").expect("set");
    s.apply(commands).expect("apply");
    let shown = |s: &EditorSession| {
        let g = game(s);
        fields_of(
            g.entity(id)
                .expect("e")
                .component(ComponentKind::Body)
                .expect("b"),
        )
    };
    assert_eq!(shown(&s)[0].value, "static");
    assert!(s.undo());
    assert_eq!(shown(&s)[0].value, "dynamic");

    let spec = game(&s);
    assert!(set_field(&spec, id, ComponentKind::Body, "kind", "sideways").is_err());
    assert!(set_field(&spec, id, ComponentKind::Body, "width", "wide").is_err());
    assert!(set_field(&spec, id, ComponentKind::Body, "nonsense", "1").is_err());
    assert!(set_field(&spec, id, ComponentKind::Sprite, "frames", "2").is_err());
    let nobody = EntityId::new(42).expect("id");
    assert!(set_field(&spec, nobody, ComponentKind::Body, "width", "1").is_err());
}

#[test]
fn choices_name_the_words_the_parser_takes() {
    for word in choices(ComponentKind::Body, "kind") {
        let f = [("kind".to_owned(), (*word).to_owned())];
        assert!(Component::parse("body", &f).is_ok(), "{word}");
    }
    for word in choices(ComponentKind::Ui, "kind") {
        let f = [("kind".to_owned(), (*word).to_owned())];
        assert!(Component::parse("ui", &f).is_ok(), "{word}");
    }
    for word in choices(ComponentKind::Control, "left") {
        let f = [("left".to_owned(), (*word).to_owned())];
        assert!(Component::parse("control", &f).is_ok(), "{word}");
    }
    assert!(choices(ComponentKind::Body, "width").is_empty());
}
