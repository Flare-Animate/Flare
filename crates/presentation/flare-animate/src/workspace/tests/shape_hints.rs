//! Shape hints on the stage: a shape tween's hints added from Modify > Shape, their dots shown on
//! the keyframes they belong to, a dot dragged onto the outline (where it snaps and places) as one
//! undo step, and Remove All Hints.

use super::*;
use flare_document::Tween;

/// A rectangle on frames 0 to 9 and another at frame 10 that is 100 units to the right, with the
/// shape tween made from the menu (as `tweens.rs` makes it).
fn tweened() -> Workspace {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.set_frame(10);
    ws.frame_edit(FrameOp::InsertKeyframe);
    ws.set_tool(Tool::Select);
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(150.0, 30.0));
    ws.end_drag();
    ws.set_frame(0);
    ws.select_layer(ws.active_layer_id().expect("layer"));
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.end_drag();
    ws.perform(MenuAction::ToggleShapeTween);
    assert_eq!(ws.selection_tween(), Some(Tween::Shape));
    ws
}

fn hint_count(ws: &Workspace) -> usize {
    let scene = ws.scene_id().expect("scene");
    let layer = ws.active_layer_id().expect("layer");
    flare_tools::hints::view(ws.document(), scene, layer, 0).map_or(0, |v| v.hints.len())
}

/// The left edge of the start shape at its middle height: a point on its outline.
fn left_edge_point(ws: &Workspace) -> Pos2 {
    let scene = ws.scene_id().expect("scene");
    let evaluated = flare_eval::evaluate_frame(ws.document(), scene, 0).expect("frame");
    let bounds = ops::shape_bounds(&evaluated.shapes[0].shape).expect("bounds");
    Pos2::new(bounds.min.x, bounds.center().y)
}

#[test]
fn a_hint_is_added_shown_on_its_keyframe_and_dragged_onto_the_edge() {
    let mut ws = tweened();
    assert_eq!(ws.label(MenuAction::AddShapeHint), "Add Shape Hint");
    assert!(ws.is_enabled(MenuAction::AddShapeHint));
    assert!(
        !ws.is_enabled(MenuAction::RemoveAllShapeHints),
        "no hints yet"
    );
    ws.perform(MenuAction::AddShapeHint);
    assert_eq!(hint_count(&ws), 1);
    let dots = ws.shape_hint_dots();
    assert_eq!(dots.len(), 1, "the start points show on the first keyframe");
    assert!(!dots[0].placed, "a new hint sits at the centre, unplaced");
    // Between the keyframes the dots are not shown.
    ws.set_frame(5);
    assert!(ws.shape_hint_dots().is_empty());
    // The end keyframe shows the end points.
    ws.set_frame(10);
    assert_eq!(ws.shape_hint_dots().len(), 1);
    ws.set_frame(0);
    // Press the dot and drop it on the left edge: it snaps there and places.
    let press = Pos2::new(
        ws.shape_hint_dots()[0].at.x as f32,
        ws.shape_hint_dots()[0].at.y as f32,
    );
    let edge = left_edge_point(&ws);
    ws.set_tool(Tool::Select);
    assert!(ws.begin_hint_drag(press), "the press takes the dot");
    ws.update_hint_drag(Pos2::new(edge.x - 1.0, edge.y + 1.0));
    ws.end_hint_drag(false);
    let placed = ws.shape_hint_dots();
    assert!(placed[0].placed, "dropped on the edge it places");
    assert!((placed[0].at.x - f64::from(edge.x)).abs() < 1e-3);
    ws.undo();
    assert!(
        !ws.shape_hint_dots()[0].placed,
        "one undo step takes the move back"
    );
}

#[test]
fn a_press_that_does_not_move_changes_nothing_and_remove_all_clears() {
    let mut ws = tweened();
    ws.perform(MenuAction::AddShapeHint);
    let dot = ws.shape_hint_dots()[0];
    let press = Pos2::new(dot.at.x as f32, dot.at.y as f32);
    ws.set_tool(Tool::Select);
    assert!(ws.begin_hint_drag(press));
    ws.end_hint_drag(false);
    assert!(
        !ws.shape_hint_dots()[0].placed,
        "a click does not snap the hint"
    );
    assert!(ws.is_enabled(MenuAction::RemoveAllShapeHints));
    ws.perform(MenuAction::RemoveAllShapeHints);
    assert_eq!(hint_count(&ws), 0);
    ws.undo();
    assert_eq!(hint_count(&ws), 1, "one undo brings them back");
}

#[test]
fn a_cancelled_drag_moves_nothing() {
    let mut ws = tweened();
    ws.perform(MenuAction::AddShapeHint);
    let dot = ws.shape_hint_dots()[0];
    let press = Pos2::new(dot.at.x as f32, dot.at.y as f32);
    let edge = left_edge_point(&ws);
    ws.set_tool(Tool::Select);
    assert!(ws.begin_hint_drag(press));
    ws.update_hint_drag(edge);
    ws.cancel_hint_drag();
    assert!(!ws.shape_hint_dots()[0].placed);
}
