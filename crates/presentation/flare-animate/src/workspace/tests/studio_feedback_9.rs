//! The ninth list of the studio's fixes: F7 on a keyframe, a sound handled as part of its frames,
//! the Free Transform frame turned with a turned symbol, and Lip Syncing in a window of its own.

use flare_commands::Command;
use flare_core::SoundId;
use flare_document::Sound;
use flare_tools::free_transform::handles::Handle;

use super::*;

/// A one-second sound (24 frames) in the library, cued on the first layer at `start`.
fn sound_at(ws: &mut Workspace, start: u32) -> SoundId {
    let sound = Sound::new(SoundId::new(), "voice", vec![1], 8000, 1, 8000).expect("sound");
    let id = sound.id();
    let scene = ws.scene_id().expect("scene");
    let layer = ws.document().scenes()[0].timeline().layers()[0].id();
    ws.session
        .apply(vec![
            Command::AddSound(sound),
            Command::SetCues {
                scene,
                layer,
                cues: vec![flare_document::SoundCue::new(start, id)],
            },
        ])
        .expect("applies");
    id
}

fn cue_starts(ws: &Workspace) -> Vec<u32> {
    ws.document().scenes()[0].timeline().layers()[0]
        .cues()
        .iter()
        .map(|c| c.start)
        .collect()
}

#[test]
fn delete_after_a_click_on_a_sound_takes_it_off_and_copy_paste_moves_it() {
    let mut ws = workspace();
    sound_at(&mut ws, 2);
    ws.frame_focus.on_frames = true;
    ws.set_frame(10);
    ws.copy_in_focus();
    ws.set_frame(20);
    ws.paste_in_focus();
    assert_eq!(cue_starts(&ws), vec![2, 20], "pasted where the playhead is");
    ws.frame_range = None;
    ws.set_frame(21);
    assert!(ws.delete_empty_frames(), "Delete acted on the sound");
    assert_eq!(
        cue_starts(&ws),
        vec![2],
        "the one on top there, the other still plays"
    );
    ws.undo();
    assert_eq!(cue_starts(&ws), vec![2, 20], "one undo step");
}

#[test]
fn the_frames_sound_is_picked_in_properties_and_none_takes_it_off() {
    let mut ws = workspace();
    rect(&mut ws);
    let sound = sound_at(&mut ws, 30);
    let (scene, layer) = (
        ws.scene_id().expect("scene"),
        ws.active_layer_id().expect("layer"),
    );
    ws.set_frame(5);
    ws.set_frame_sound(scene, layer, None, Some(sound));
    assert_eq!(
        cue_starts(&ws),
        vec![0, 30],
        "a new sound starts on the playhead's keyframe"
    );
    ws.set_frame_sound(scene, layer, Some(0), None);
    assert_eq!(cue_starts(&ws), vec![30]);
}

#[test]
fn a_turned_symbol_keeps_a_frame_along_its_own_sides_and_scales_along_them() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.set_tool(Tool::FreeTransform);
    assert!(
        ws.turned_box().is_none(),
        "upright, the frame is the box around it"
    );
    // A quarter turn clockwise about its middle (60, 35): its width now runs down the stage.
    ws.apply_to_selection(flare_tools::free_transform::handles::rotation_matrix(
        Pos2::new(60.0, 35.0),
        std::f64::consts::FRAC_PI_2,
    ));
    let frame = ws.turned_box().expect("a frame turned with it");
    let right = frame.handle(Handle::Right);
    assert!((right - Pos2::new(60.0, 85.0)).length() < 0.5, "{right:?}");
    // The handle on the symbol's right side, dragged 50 further down, makes it half as wide
    // again, along its own width: across the stage it stays as it was.
    ws.begin_drag(right);
    assert!(
        matches!(
            ws.drag.map(|d| d.mode),
            Some(DragMode::Scale(Handle::Right))
        ),
        "the handle where the symbol's right side is"
    );
    ws.update_drag(right + egui::vec2(0.0, 50.0));
    ws.end_drag();
    let bounds = ws.selection_bounds().expect("bounds");
    assert!((bounds.width() - 50.0).abs() < 0.5, "{bounds:?}");
    assert!((bounds.height() - 150.0).abs() < 0.5, "{bounds:?}");
    let still = ws.turned_box().expect("still turned");
    assert!((still.handle(Handle::Right) - Pos2::new(60.0, 135.0)).length() < 0.5);
}

#[test]
fn f7_on_a_keyframe_puts_the_blank_one_on_the_next_frame_on_every_selected_layer() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_frame(0);
    ws.perform(MenuAction::InsertBlankKeyframe);
    assert_eq!(ws.frame(), 1, "the playhead goes to it");
    let spans: Vec<(u32, u32)> = ws.document().scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect();
    assert_eq!(spans, vec![(0, 1), (1, 23)]);
}

#[test]
fn a_symbol_let_go_on_the_stage_goes_there_on_the_active_layer_selected() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let symbol = ws.document().symbols()[0].id();
    let layers = ws.document().scenes()[0].timeline().layers().len();
    ws.place_symbol_at(symbol, Pos2::new(300.0, 200.0));
    assert_eq!(
        ws.document().scenes()[0].timeline().layers().len(),
        layers,
        "on the active layer, not a new one"
    );
    let bounds = ws.selection_bounds().expect("the new instance is selected");
    assert!(
        (bounds.center() - Pos2::new(300.0, 200.0)).length() < 0.5,
        "{bounds:?}"
    );
    ws.undo();
    assert_eq!(drawing_count(&ws), 1, "one undo step");
}

/// A merged rectangle with a box drawn across its right half, so the part inside is selected.
fn cut_rectangle() -> Workspace {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = egui::Color32::TRANSPARENT;
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
    ws.lasso = vec![
        Pos2::new(50.0, -10.0),
        Pos2::new(150.0, -10.0),
        Pos2::new(150.0, 110.0),
        Pos2::new(50.0, 110.0),
    ];
    ws.finish_lasso(false);
    ws
}

#[test]
fn a_part_selected_and_let_go_untouched_leaves_the_drawing_whole() {
    let mut ws = cut_rectangle();
    let pieces = drawing_count(&ws);
    assert!(pieces >= 2, "cut to select the part: {pieces}");
    ws.rejoin_untouched_cut();
    assert_eq!(drawing_count(&ws), pieces, "still selected, still cut");
    ws.clear_selection();
    ws.rejoin_untouched_cut();
    assert_eq!(drawing_count(&ws), pieces - 1, "whole again once let go");
    // Moved, the part stays apart, as in Animate.
    let mut ws = cut_rectangle();
    ws.move_selection(egui::vec2(30.0, 0.0));
    ws.clear_selection();
    ws.rejoin_untouched_cut();
    assert_eq!(drawing_count(&ws), pieces);
}

#[test]
fn union_joins_the_selected_pieces_back_into_one() {
    let mut ws = cut_rectangle();
    ws.untouched_cut = None;
    ws.set_tool(Tool::Select);
    ws.select_all();
    assert!(ws.is_enabled(MenuAction::UnionShapes));
    let before = drawing_count(&ws);
    ws.perform(MenuAction::UnionShapes);
    assert_eq!(drawing_count(&ws), before - 1, "the two fills are one");
    assert_eq!(ws.selection_all().len(), 1, "and it is selected");
    ws.undo();
    assert_eq!(drawing_count(&ws), before, "one undo step");
}
