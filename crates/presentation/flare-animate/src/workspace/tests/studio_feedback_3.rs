//! The studio's third round of notes.

use super::*;

fn spans_of(ws: &Workspace, layer: LayerId) -> Vec<(u32, u32)> {
    ws.layer(layer)
        .expect("layer")
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

/// One layer with keyframes at 0, 5 and 8, the last held to the end of the scene.
fn three_keyframes() -> (Workspace, LayerId) {
    let mut ws = workspace();
    rect(&mut ws);
    let layer = ws.active_layer_id().expect("layer");
    for frame in [5, 8] {
        ws.set_frame(frame);
        ws.perform(MenuAction::InsertKeyframe);
    }
    assert_eq!(spans_of(&ws, layer), vec![(0, 5), (5, 3), (8, 16)]);
    (ws, layer)
}

#[test]
fn shift_f6_clears_every_selected_keyframe_and_shift_f5_removes_every_selected_frame() {
    let (mut ws, layer) = three_keyframes();
    ws.select_frames(layer, 4, 8);
    ws.perform(MenuAction::ClearKeyframe);
    assert_eq!(
        spans_of(&ws, layer),
        vec![(0, 24)],
        "both keyframes cleared"
    );
    ws.undo();
    assert_eq!(
        spans_of(&ws, layer),
        vec![(0, 5), (5, 3), (8, 16)],
        "one step"
    );

    ws.select_frames(layer, 2, 6);
    ws.perform(MenuAction::RemoveFrame);
    assert_eq!(
        spans_of(&ws, layer),
        vec![(0, 2), (2, 1), (3, 16)],
        "five frames out"
    );
    ws.undo();
    assert_eq!(spans_of(&ws, layer), vec![(0, 5), (5, 3), (8, 16)]);
}

#[test]
fn several_graphics_selected_share_the_looping_settings_and_change_together() {
    let mut ws = workspace();
    ws.library.new_kind = flare_document::SymbolKind::Graphic;
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let first = ws.selected.expect("the first instance");
    ws.set_tool(Tool::Rectangle);
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 60.0));
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(220.0, 35.0), false);
    ws.convert_selection_to_symbol();
    let second = ws.selected.expect("the second instance");
    assert_ne!(first, second);
    ws.selected = Some(first);
    ws.also_selected = vec![second];
    let (now, _) = ws.selected_playback().expect("both are graphics");
    assert_eq!(now.mode, flare_document::PlayMode::Loop);
    let steps = ws.active().undo_labels().count();
    ws.set_selection_playback(flare_document::Playback {
        mode: flare_document::PlayMode::PlayOnceReverse,
        first_frame: 0,
    });
    assert_eq!(
        ws.active().undo_labels().count(),
        steps + 1,
        "one undo step"
    );
    for at in [first, second] {
        ws.selected = Some(at);
        ws.also_selected.clear();
        assert_eq!(
            ws.selected_playback().map(|(p, _)| p.mode),
            Some(flare_document::PlayMode::PlayOnceReverse)
        );
    }
}

#[test]
fn a_picked_keyframe_dragged_moves_alone_and_an_unpicked_one_starts_a_box() {
    let (mut ws, layer) = three_keyframes();
    // Not picked yet: the press starts a box of frames, as in Animate.
    assert!(!ws.begin_span_drag(layer, 5.5, 0.1));
    ws.click_frame(layer, 5);
    assert!(
        !ws.begin_frames_drag(layer, 5.5),
        "one keyframe is dragged as a keyframe"
    );
    assert!(ws.begin_span_drag(layer, 5.5, 0.1));
    ws.update_span_drag(7, None);
    ws.end_span_drag();
    assert_eq!(
        spans_of(&ws, layer),
        vec![(0, 7), (7, 1), (8, 16)],
        "the keyframe before holds the frames it left: no gap"
    );
}

#[test]
fn keyframes_selected_on_several_layers_move_together() {
    let (mut ws, first) = three_keyframes();
    ws.add_layer();
    let second = ws.active_layer_id().expect("second");
    ws.set_frame(0);
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 60.0));
    ws.set_frame(5);
    ws.perform(MenuAction::InsertKeyframe);
    let before = spans_of(&ws, second);
    assert!(before.iter().any(|(s, _)| *s == 5), "{before:?}");
    ws.select_frames(first, 5, 5);
    ws.frame_range_more = vec![second];
    // The press is on the second layer's row, inside the selection.
    assert!(ws.begin_frames_drag(second, 5.5));
    ws.update_span_drag(6, None);
    ws.end_span_drag();
    assert!(
        spans_of(&ws, first).iter().any(|(s, _)| *s == 6),
        "{:?}",
        spans_of(&ws, first)
    );
    assert!(
        spans_of(&ws, second).iter().any(|(s, _)| *s == 6),
        "{:?}",
        spans_of(&ws, second)
    );
    assert_eq!(
        ws.selected_frame_layers(),
        vec![first, second],
        "still selected on both"
    );
    ws.undo();
    assert_eq!(spans_of(&ws, second), before, "one undo step");
}

#[test]
fn a_click_on_a_frame_that_shows_something_turns_properties_to_object() {
    let (mut ws, layer) = three_keyframes();
    ws.click_frame(layer, 0);
    assert_eq!(ws.props_context(), PropsContext::Object);
    assert_eq!(ws.selected_frame_layers(), vec![layer]);
    ws.add_layer();
    let empty = ws.active_layer_id().expect("empty layer");
    ws.click_frame(empty, 0);
    assert_eq!(
        ws.props_context(),
        PropsContext::Frame,
        "nothing there: the frame"
    );
}

#[test]
fn a_new_layer_goes_just_above_the_active_one() {
    let (mut ws, layer) = three_keyframes();
    ws.add_layer();
    let layers = ws.document().scenes()[0].timeline().layers();
    assert_eq!(layers[1].id(), layer);
    assert_eq!(ws.active_layer_id(), Some(layers[0].id()));
}

#[test]
fn the_bucket_closes_no_gaps_unless_told_to() {
    assert_eq!(
        workspace().paint.gap,
        flare_tools::paint::GapSize::DontClose
    );
}

fn instance_matrix(ws: &Workspace) -> glamx::DAffine2 {
    let scene = ws.scene_id().expect("scene");
    let at = ws.selected.expect("selected");
    match ops::find_element(ws.document(), scene, at) {
        Some(flare_document::Content::Instance(i)) => i.transform().as_affine(),
        other => panic!("not an instance: {other:?}"),
    }
}

#[test]
fn remove_transform_takes_off_scale_and_rotation_and_keeps_the_place() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.perform(MenuAction::RotateClockwise);
    ws.perform(MenuAction::ScaleUp);
    let turned = instance_matrix(&ws);
    assert!(turned.matrix2 != glamx::DMat2::IDENTITY);
    assert!(ws.is_enabled(MenuAction::RemoveTransform));
    ws.perform(MenuAction::RemoveTransform);
    let plain = instance_matrix(&ws);
    assert_eq!(plain.matrix2, glamx::DMat2::IDENTITY);
    assert_eq!(
        plain.translation, turned.translation,
        "the registration point stays"
    );
    ws.undo();
    assert_eq!(instance_matrix(&ws), turned, "one undo step");
    // A drawing has no transform of its own to take off.
    let mut ws = workspace();
    draw_and_select(&mut ws);
    assert!(!ws.is_enabled(MenuAction::RemoveTransform));
}

#[test]
fn ctrl_shift_z_removes_a_transform_f1_makes_a_classic_tween_and_enter_plays_from_the_timeline() {
    use egui::{Key, Modifiers};
    let ctx = egui::Context::default();
    let mut ws = workspace();
    run(&mut ws, &ctx, 0.0);
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.perform(MenuAction::RotateClockwise);
    pass(
        &mut ws,
        &ctx,
        input(
            0.1,
            vec![key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
        ),
    );
    assert_eq!(instance_matrix(&ws).matrix2, glamx::DMat2::IDENTITY);
    assert_eq!(MenuAction::ToggleMotionTween.shortcut(), Some("F1"));
    // Enter after a click among the frames plays, as Space does.
    ws.frame_focus.on_frames = true;
    assert!(!ws.is_playing());
    pass(
        &mut ws,
        &ctx,
        input(0.2, vec![key(Key::Enter, Modifiers::NONE)]),
    );
    assert!(ws.is_playing());
    pass(
        &mut ws,
        &ctx,
        input(0.3, vec![key(Key::Enter, Modifiers::NONE)]),
    );
    assert!(!ws.is_playing());
}

#[test]
fn edit_symbol_on_a_selected_instance_edits_it_in_place() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.perform(MenuAction::EditSymbol);
    assert!(ws.in_symbol());
    assert!(
        ws.in_place().is_some(),
        "in place, with the frame around it"
    );
}
