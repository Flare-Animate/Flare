//! Modify › Combine Objects in the workspace: the selected shapes of a keyframe combine as one undo
//! step, and a selection that cannot combine is refused in words and changes nothing.

use super::*;

#[test]
fn union_of_two_selected_rectangles_is_one_shape_and_one_undo_step() {
    let mut ws = workspace();
    rect(&mut ws); // from (10, 10) to (110, 60)
    ws.commit_rectangle(Pos2::new(60.0, 30.0), Pos2::new(160.0, 90.0));
    assert_eq!(drawings(&ws).len(), 2);
    let steps = ws.active().undo_labels().count();
    ws.select_all();
    assert!(ws.is_enabled(MenuAction::CombineUnion));
    ws.perform(MenuAction::CombineUnion);
    assert_eq!(drawings(&ws).len(), 1, "one shape is left");
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.undo();
    assert_eq!(drawings(&ws).len(), 2, "both rectangles are back");
}

#[test]
fn combining_one_shape_is_refused_and_changes_nothing() {
    let mut ws = workspace();
    rect(&mut ws);
    let before = ws.document().clone();
    ws.select_all();
    assert!(!ws.is_enabled(MenuAction::CombineCrop));
    ws.perform(MenuAction::CombineCrop);
    assert_eq!(ws.document(), &before);
}
