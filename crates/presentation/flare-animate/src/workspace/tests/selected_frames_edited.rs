//! Selecting frames edits them together: with a run of a layer's frames selected in the
//! timeline, its keyframes in them are on the stage, picked and transformed together, and the
//! other layers are left alone, without turning Edit Multiple Frames on.

use super::*;
use flare_core::LayerId;
use flare_editor::loop_range::LoopRange;
use glamx::{DAffine2, DVec2};

/// Keyframes at frames 0, 8 and 16 of a layer, a rectangle further right in each, and above it
/// a second layer with a rectangle lower down at frame 8. Returns the first layer's id and the
/// second's.
fn walk_and_other() -> (Workspace, LayerId, LayerId) {
    let mut ws = workspace();
    rect(&mut ws);
    for (frame, x) in [(8, 200.0), (16, 400.0)] {
        ws.set_frame(frame);
        ws.perform(MenuAction::InsertBlankKeyframe);
        ws.commit_rectangle(Pos2::new(x, 10.0), Pos2::new(x + 100.0, 60.0));
    }
    let walk = ws.active_layer_id().expect("walk layer");
    ws.perform(MenuAction::NewLayer);
    let other = ws.active_layer_id().expect("other layer");
    assert_ne!(walk, other);
    ws.commit_rectangle(Pos2::new(200.0, 300.0), Pos2::new(300.0, 350.0));
    ws.set_frame(0);
    (ws, walk, other)
}

fn lefts(ws: &Workspace, layer: LayerId) -> Vec<f32> {
    ws.layer(layer)
        .expect("layer")
        .spans()
        .iter()
        .filter_map(|s| match s.content() {
            Content::Shape(shape) => ops::shape_bounds(shape).map(|b| b.min.x),
            _ => None,
        })
        .collect()
}

#[test]
fn selected_frames_are_the_range_edited_and_only_their_layer_shows() {
    let (mut ws, walk, _) = walk_and_other();
    assert_eq!(ws.multi_frame_range(), None, "nothing selected");
    ws.select_frames(walk, 4, 4);
    assert_eq!(ws.multi_frame_range(), None, "one frame is not several");
    ws.select_frames(walk, 0, 16);
    assert!(!ws.editing_multiple_frames(), "the switch stays off");
    assert_eq!(ws.multi_frame_range(), Some(LoopRange::new(0, 16)));
    assert_eq!(ws.multi_frame_layer(), Some(walk));
    assert_eq!(ws.multi_frames_shown(), vec![0, 8, 16]);
    let onion = ws.effective_onion();
    assert_eq!(onion.multi, Some(LoopRange::new(0, 16)));
    assert_eq!(
        ws.ghost_layer(onion),
        Some(walk),
        "the other layer is not drawn in"
    );
    // The switch, turned on, takes in every layer again.
    ws.set_edit_multiple_frames(true);
    assert_eq!(ws.multi_frame_layer(), None);
}

#[test]
fn select_all_and_a_transform_take_the_selected_frames_of_their_layer_only() {
    let (mut ws, walk, other) = walk_and_other();
    ws.select_frames(walk, 0, 16);
    ws.select_all();
    let picked = ws.selection_all();
    let mut starts: Vec<u32> = picked.iter().map(|s| s.start).collect();
    starts.sort_unstable();
    assert_eq!(starts, vec![0, 8, 16]);
    assert!(picked.iter().all(|s| s.layer == walk), "{picked:?}");
    let (before, other_before) = (lefts(&ws, walk), lefts(&ws, other));
    ws.transform_selection(DAffine2::from_translation(DVec2::new(50.0, 0.0)));
    let after = lefts(&ws, walk);
    for (a, b) in before.iter().zip(&after) {
        assert!((b - a - 50.0).abs() < 1e-3, "{before:?} -> {after:?}");
    }
    assert_eq!(lefts(&ws, other), other_before, "the other layer stays");
    ws.undo();
    assert_eq!(lefts(&ws, walk), before, "one undo step");
}

#[test]
fn a_click_picks_from_the_selected_frames_but_not_another_layer_s() {
    let (mut ws, walk, _) = walk_and_other();
    let walk_at_8 = Pos2::new(250.0, 35.0);
    let other_at_8 = Pos2::new(250.0, 325.0);
    ws.select_at(walk_at_8, false);
    assert!(ws.selected.is_none(), "not on the playhead's frame");
    ws.select_frames(walk, 0, 10);
    // Each UI pass checks the selection against the frames edited; this stands in for one.
    ws.refresh_selection();
    ws.select_at(walk_at_8, false);
    assert_eq!(ws.selected.map(|s| (s.layer, s.start)), Some((walk, 8)));
    ws.select_at(other_at_8, false);
    assert!(ws.selected.is_none(), "another layer's frame is not edited");
    // Selecting a single frame again leaves only the playhead's frame to pick from.
    ws.select_at(walk_at_8, false);
    ws.select_frames(walk, 2, 2);
    ws.refresh_selection();
    assert!(ws.selected.is_none(), "dropped once it is off the stage");
}
