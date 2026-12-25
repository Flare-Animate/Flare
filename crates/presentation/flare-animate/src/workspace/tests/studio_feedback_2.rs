//! The studio's second round of notes: frames on locked layers and on several layers, a click on
//! a frame selecting its drawing, the Properties panel following what was done, and a bend line's
//! presets and point kinds.

use super::*;
use flare_document::{BendPreset, Deformer, VertexKind};
use flare_tools::deformer::Preset;

fn spans_of(ws: &Workspace, layer: LayerId) -> Vec<(u32, u32)> {
    ws.layer(layer)
        .expect("layer")
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

#[test]
fn frames_are_inserted_on_a_locked_layer_and_on_every_layer_a_box_took_in() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_frame(0);
    let first = ws.active_layer_id().expect("layer");
    ws.add_layer();
    let second = ws.active_layer_id().expect("second");
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 60.0));
    // Locked on the stage, not in the timeline.
    ws.toggle_layer_locked(second);
    assert!(ws.layer(second).expect("second").is_locked());
    assert!(ws.is_enabled(MenuAction::InsertFrame));
    let held = spans_of(&ws, second)[0].1;
    ws.perform(MenuAction::InsertFrame);
    assert_eq!(
        spans_of(&ws, second),
        vec![(0, held + 1)],
        "a frame on the locked layer"
    );
    // A box over both layers: Insert Frame lengthens both, in one undo step.
    let first_held = spans_of(&ws, first)[0].1;
    ws.select_frames(first, 0, 0);
    ws.frame_range_more = vec![second];
    let steps = ws.active().undo_labels().count();
    ws.perform(MenuAction::InsertFrame);
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    assert_eq!(spans_of(&ws, first), vec![(0, first_held + 1)]);
    assert_eq!(spans_of(&ws, second), vec![(0, held + 2)]);
    // Selecting frames on one layer again forgets the others.
    ws.select_frames(first, 0, 1);
    assert_eq!(ws.selected_frame_layers(), vec![first]);
}

#[test]
fn a_click_on_a_frame_selects_its_drawing_and_the_panel_follows_what_was_done() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 60.0));
    let layer = ws.active_layer_id().expect("layer");
    ws.set_tool(Tool::Rectangle);
    assert_eq!(
        ws.props_context(),
        PropsContext::Tool,
        "a tool picked shows Tool"
    );
    ws.select_frame_contents(layer, 0);
    assert_eq!(ws.selection_all().len(), 2, "both drawings on the frame");
    assert_eq!(ws.props_context(), PropsContext::Object);
    ws.show_props_context(PropsContext::Frame);
    assert_eq!(ws.props_context(), PropsContext::Frame);
    // A tween made turns the panel to Frame.
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(60.0, 35.0), false);
    assert_eq!(ws.props_context(), PropsContext::Object);
    ws.perform(MenuAction::ToggleMotionTween);
    assert_eq!(ws.props_context(), PropsContext::Frame);
    // A locked layer's frame selects nothing on the stage.
    ws.toggle_layer_locked(layer);
    ws.select_frame_contents(layer, 0);
    assert!(ws.selection_all().is_empty());
}

#[test]
fn a_bend_line_takes_a_preset_and_its_point_gets_handles() {
    let (mut ws, _) = with_symbol();
    ws.set_tool(Tool::BendLine);
    assert!(
        ws.warp_shown().is_some(),
        "the line is on the selected symbol"
    );
    ws.warp_preset(Preset::Bend(BendPreset::S));
    let bent = |ws: &Workspace| match ws.warp_shown() {
        Some((Deformer::Bend(bend), _)) => bend,
        other => panic!("a bend line, not {other:?}"),
    };
    assert!(!bent(&ws).is_rest());
    ws.springs.warp.vertex = Some(1);
    ws.warp_vertex_kind(VertexKind::Cusp);
    let line = bent(&ws);
    let vertex = line.vertices()[1];
    assert_eq!(vertex.kind, VertexKind::Cusp);
    assert_ne!(
        vertex.handle_out,
        glamx::DVec2::ZERO,
        "starts with the curve's handles"
    );
}
