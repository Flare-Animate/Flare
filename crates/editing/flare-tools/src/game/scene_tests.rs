#![allow(clippy::expect_used)]

use super::*;
use flare_core::{DocumentId, FrameRate, LayerId, SceneId};
use flare_document::{Layer, Scene, Timeline};
use flare_game::{BodyKind, DestroyWho, Key};
use flare_history::EditorSession;

fn session() -> EditorSession {
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    EditorSession::new(document)
}

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn spec(s: &EditorSession) -> &GameSpec {
    s.document().game().expect("game")
}

/// A hero with a body and a control at x=10, and a wall at x=200.
fn game() -> EditorSession {
    let mut s = session();
    let (hero, c) = add_entity(s.document(), "Hero", None).expect("add");
    s.apply(c).expect("apply");
    let hero_parts = [
        ("transform", fields(&[("x", "10"), ("y", "20")])),
        (
            "body",
            fields(&[("kind", "kinematic"), ("width", "20"), ("height", "20")]),
        ),
        ("control", fields(&[("speed", "60")])),
    ];
    for (kind, f) in hero_parts {
        s.apply(set_component(hero, kind, &f).expect("set"))
            .expect("apply");
    }
    let (wall, c) = add_entity(s.document(), "Wall", None).expect("add");
    s.apply(c).expect("apply");
    let at = fields(&[("x", "200")]);
    s.apply(set_component(wall, "transform", &at).expect("t"))
        .expect("apply");
    s
}

#[test]
fn items_carry_position_size_and_role_and_the_topmost_is_hit() {
    let s = game();
    let list = items(spec(&s));
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].role, Role::Body(BodyKind::Kinematic));
    assert_eq!((list[0].x, list[0].width), (10.0, 20.0));
    assert!(list[0].controlled);
    assert_eq!(list[1].role, Role::Marker);
    assert_eq!(list[1].width, MARKER_SIZE);
    assert_eq!(hit(&list, 15.0, 25.0), Some(list[0].id));
    assert_eq!(hit(&list, 210.0, 5.0), Some(list[1].id));
    assert_eq!(hit(&list, 100.0, 100.0), None);
}

#[test]
fn a_move_is_one_undo_step_keeps_the_rest_and_refuses_bad_places() {
    let mut s = game();
    let id = items(spec(&s))[0].id;
    let commands = move_to(spec(&s), id, 50.0, 60.0).expect("move");
    s.apply(commands).expect("apply");
    let moved = items(spec(&s))[0].clone();
    assert_eq!((moved.x, moved.y), (50.0, 60.0));
    assert!(s.undo());
    assert_eq!(items(spec(&s))[0].x, 10.0);
    assert!(move_to(spec(&s), id, f64::NAN, 0.0).is_err());
    assert!(move_to(spec(&s), id, 1.0e9, 0.0).is_err());
    let nobody = EntityId::new(99).expect("id");
    assert!(move_to(spec(&s), nobody, 0.0, 0.0).is_err());
}

#[test]
fn a_live_run_moves_a_controlled_body_and_refuses_what_cannot_start() {
    let s = game();
    let mut run = LiveRun::start(s.document(), 60.0).expect("start");
    let before = run.items()[0].x;
    for _ in 0..30 {
        run.step(&[Key::Right]).expect("step");
    }
    assert!(run.items()[0].x > before, "held right moves the hero");
    assert_eq!(run.items()[1].x, 200.0, "the wall stays");
    assert_eq!(run.frames(), 30);
    let empty = session();
    assert!(LiveRun::start(empty.document(), 60.0).is_err());
    assert!(LiveRun::start(s.document(), 0.0).is_err());
}

#[test]
fn a_hook_is_a_block_and_a_zone_is_added_with_it() {
    let mut s = game();
    let wall = items(spec(&s))[1].id;
    let commands = add_block(s.document(), wall, "zone", "visitor", true).expect("block");
    assert_eq!(commands.len(), 2, "the zone and the hook");
    s.apply(commands).expect("apply");
    let list = blocks(spec(&s));
    let hook = list.iter().find(|b| b.owner == wall).expect("the block");
    assert_eq!(hook.when, BlockWhen::ZoneEntered);
    assert!(hook.does.contains(&BlockDo::CameraFollows));
    assert!(hook.does.contains(&BlockDo::Destroy(DestroyWho::Visitor)));
    let keys = list
        .iter()
        .filter(|b| matches!(b.when, BlockWhen::Key(_)))
        .count();
    assert_eq!(keys, 4, "a control reads as four key blocks");
    assert!(s.undo(), "one undo removes zone and hook together");
    assert!(blocks(spec(&s)).iter().all(|b| b.owner != wall));
    assert!(add_block(s.document(), wall, "never", "never", false).is_err());
    assert!(add_block(s.document(), wall, "zone", "everyone", false).is_err());
    let nobody = EntityId::new(99).expect("id");
    assert!(add_block(s.document(), nobody, "zone", "never", false).is_err());
}

#[test]
fn an_action_block_needs_no_zone() {
    let s = game();
    let hero = items(spec(&s))[0].id;
    let commands = add_block(s.document(), hero, "action:jump", "never", false).expect("block");
    assert_eq!(commands.len(), 1);
}

#[test]
fn the_scene_and_the_sheet_describe_themselves_as_json() {
    let mut s = game();
    let hero = items(spec(&s))[0].id;
    let commands = add_block(s.document(), hero, "action:jump", "this", false).expect("block");
    s.apply(commands).expect("apply");
    let scene = scene_json(spec(&s));
    assert_eq!(scene[0]["name"], "Hero");
    assert_eq!(scene[0]["role"], "kinematic body");
    assert_eq!(scene[1]["role"], "marker");
    let sheet = blocks_json(spec(&s));
    let sheet = sheet.as_array().expect("array");
    assert!(sheet.iter().any(|b| b["when"] == "action:jump"));
    assert!(sheet.iter().any(|b| b["when"] == "key:left"));
}
