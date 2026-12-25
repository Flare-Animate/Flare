//! The Game panel as an editor: ready-made entities, moves in the scene, inspector fields, event
//! blocks and the live Play, Pause and Stop, each refused cleanly when the library says no, and
//! the panel drawn wide and phone-narrow.

use super::*;
use crate::workspace::panels::game::PendingField;
use flare_game::ComponentKind;
use flare_tools::game::{Template, blocks, items};

fn game_items(ws: &Workspace) -> Vec<flare_tools::game::SceneItem> {
    ws.document().game().map(items).unwrap_or_default()
}

#[test]
fn a_template_entity_lands_in_the_scene_and_a_move_is_one_undo_step() {
    let mut ws = workspace();
    ws.game.template = Template::Player;
    ws.game_add_entity("Hero");
    let id = ws.game.selected.expect("chosen");
    let placed = game_items(&ws)[0].clone();
    assert!(placed.controlled, "the player template has a control");
    ws.game_move(id, 300.0, 120.0);
    let moved = game_items(&ws)[0].clone();
    assert_eq!((moved.x, moved.y), (300.0, 120.0));
    ws.undo();
    assert_eq!(game_items(&ws)[0].x, placed.x, "one undo puts it back");
    let revision = ws.active().revision();
    ws.game_move(id, f64::INFINITY, 0.0);
    assert_eq!(
        ws.active().revision(),
        revision,
        "a bad place changes nothing"
    );
    assert!(ws.status().is_some_and(|s| s.contains("cannot")));
}

#[test]
fn an_inspector_field_is_set_and_a_bad_value_is_refused_unchanged() {
    let mut ws = workspace();
    ws.game.template = Template::Ball;
    ws.game_add_entity("Ball");
    let entity = ws.game.selected.expect("chosen");
    let edit = |value: &str| PendingField {
        entity,
        kind: ComponentKind::Body,
        name: "width",
        value: value.to_owned(),
    };
    ws.game_set_field(&edit("64"));
    assert_eq!(game_items(&ws)[0].width, 64.0);
    ws.undo();
    assert_eq!(game_items(&ws)[0].width, 24.0);
    let revision = ws.active().revision();
    ws.game_set_field(&edit("wide"));
    ws.game_set_field(&edit("-5"));
    assert_eq!(ws.active().revision(), revision);
    assert!(ws.status().is_some_and(|s| s.contains("cannot")));
}

#[test]
fn an_event_block_is_added_with_its_zone_and_an_empty_action_is_refused() {
    let mut ws = workspace();
    ws.game_add_entity("Door");
    ws.game.block_on_zone = true;
    ws.game.block_destroy = 2;
    ws.game_add_block();
    let game = ws.document().game().expect("game");
    assert_eq!(blocks(game).len(), 1);
    assert!(
        game.entity(ws.game.selected.expect("chosen"))
            .and_then(|e| e.component(ComponentKind::Trigger))
            .is_some(),
        "the zone came with it"
    );
    ws.undo();
    assert!(blocks(ws.document().game().expect("game")).is_empty());
    ws.game.block_on_zone = false;
    ws.game.block_action = "  ".to_owned();
    let revision = ws.active().revision();
    ws.game_add_block();
    assert_eq!(ws.active().revision(), revision);
    assert!(ws.status().is_some_and(|s| s.contains("cannot")));
}

#[test]
fn a_picture_that_is_not_in_the_library_is_refused() {
    let mut ws = workspace();
    ws.game_add_entity("Hero");
    let revision = ws.active().revision();
    ws.game_set_symbol(Some(flare_core::SymbolId::new()));
    assert_eq!(ws.active().revision(), revision);
    assert!(ws.status().is_some_and(|s| s.contains("cannot")));
}

#[test]
fn play_pause_and_stop_run_the_live_game_and_a_game_with_nothing_says_so() {
    let mut ws = workspace();
    ws.game_play();
    assert!(!ws.game.playing && ws.game.live.is_none());
    assert!(ws.status().is_some_and(|s| s.contains("no game")));

    ws.game.template = Template::Player;
    ws.game_add_entity("Hero");
    ws.game_play();
    assert!(ws.game.playing && ws.game.live.is_some());
    let ctx = egui::Context::default();
    for frame in 0..30 {
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 500.0));
        let _ = nodes_in(&mut ws, &ctx, area, Pane::Game, f64::from(frame) / 60.0);
    }
    let frames = ws.game.live.as_ref().expect("live").frames();
    assert!(frames > 0, "the game stepped while it played");
    ws.game_pause();
    assert!(!ws.game.playing && ws.game.live.is_some());
    let held = ws.game.live.as_ref().expect("live").frames();
    let _ = nodes_in(
        &mut ws,
        &ctx,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 500.0)),
        Pane::Game,
        1.0,
    );
    assert_eq!(
        ws.game.live.as_ref().expect("live").frames(),
        held,
        "paused is still"
    );
    ws.game_stop();
    assert!(ws.game.live.is_none() && !ws.game.playing);
    assert_eq!(
        ws.document().game().map(items).expect("items")[0].x,
        game_items(&ws)[0].x,
        "the description is untouched by a run"
    );
}

fn nodes_in(
    ws: &mut Workspace,
    ctx: &egui::Context,
    area: Rect,
    pane: Pane,
    time: f64,
) -> Vec<(egui::accesskit::NodeId, Rect)> {
    ctx.enable_accesskit();
    let mut out = ctx.run_ui(input(time, vec![]), |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ws.pane_contents(ui, pane)
        });
    });
    out.textures_delta.clear();
    out.platform_output
        .accesskit_update
        .into_iter()
        .flat_map(|u| u.nodes)
        .filter_map(|(id, n)| {
            let b = n.bounds()?;
            Some((
                id,
                Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                ),
            ))
        })
        .collect()
}

#[test]
fn each_game_pane_draws_wide_and_phone_narrow_without_a_control_past_the_edge() {
    for (width, height) in [(1000.0_f32, 600.0_f32), (390.0, 700.0)] {
        let mut ws = workspace();
        for template in [Template::Player, Template::Platform, Template::Coin] {
            ws.game.template = template;
            ws.game_add_entity(template.name());
        }
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height));
        for pane in [
            Pane::Game,
            Pane::GameHierarchy,
            Pane::GameAssets,
            Pane::GameInspector,
            Pane::GameEvents,
        ] {
            let mut nodes = Vec::new();
            for step in 0..3 {
                nodes = nodes_in(&mut ws, &ctx, area, pane, f64::from(step) * 0.1);
            }
            assert!(!nodes.is_empty(), "{width}: {pane:?} drew something");
            for (_, rect) in nodes {
                assert!(
                    rect.min.x < area.right() && rect.min.x >= area.left() - 1.0,
                    "{width}: {pane:?}: a control starts at {} outside the panel",
                    rect.min.x
                );
            }
        }
    }
}
