//! The studio's first round of notes: the selection box, Select All, Convert to Symbol of several
//! drawings, Asset Warp on the selected symbol and Create Classic Tween on a second layer.

use super::*;
use flare_document::Tween;

/// Three 50 by 30 rectangles side by side on the first layer.
fn three_drawings() -> Workspace {
    let mut ws = workspace();
    for x in [10.0, 100.0, 190.0] {
        ws.commit_rectangle(Pos2::new(x, 10.0), Pos2::new(x + 50.0, 40.0));
    }
    assert_eq!(drawings(&ws).len(), 3);
    ws.set_tool(Tool::Select);
    ws
}

#[test]
fn a_box_dragged_from_empty_stage_selects_what_it_takes_in() {
    let mut ws = three_drawings();
    ws.begin_drag(Pos2::new(5.0, 300.0));
    ws.update_drag(Pos2::new(170.0, 5.0));
    ws.end_drag();
    assert_eq!(ws.selection_all().len(), 2, "the two on the left");
    // Shift adds the third; nothing moved.
    let before = ws.document().clone();
    ws.begin_drag_with(Pos2::new(180.0, 300.0), true);
    ws.update_drag(Pos2::new(300.0, 5.0));
    ws.end_drag();
    assert_eq!(ws.selection_all().len(), 3);
    assert_eq!(ws.document(), &before);
    // A click on empty stage lets go of it all.
    ws.begin_drag(Pos2::new(5.0, 300.0));
    ws.end_drag();
    assert!(ws.selection_all().is_empty());
}

#[test]
fn ctrl_a_selects_all_and_f8_puts_every_selected_drawing_in_one_symbol() {
    assert_eq!(MenuAction::SelectAll.shortcut(), Some("CmdOrCtrl+A"));
    assert_eq!(
        MenuAction::DeselectAll.shortcut(),
        Some("CmdOrCtrl+Shift+A")
    );
    let mut ws = three_drawings();
    ws.perform(MenuAction::SelectAll);
    assert_eq!(ws.selection_all().len(), 3);
    let steps = ws.active().undo_labels().count();
    // F8 opens the dialog; OK makes the symbol.
    ws.perform(MenuAction::ConvertToSymbol);
    ws.confirm_symbol_dialog();
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    let left = drawings(&ws);
    assert_eq!(left.len(), 1, "one instance in their place");
    let Content::Instance(instance) = &left[0] else {
        panic!("an instance")
    };
    let symbol = ws.document().symbol(instance.symbol()).expect("symbol");
    let inner = &symbol.timeline().layers()[0];
    assert_eq!(inner.span_at(0).expect("keyframe").element_count(), 3);
    assert_eq!(ws.selection_all().len(), 1, "the instance is selected");
}

#[test]
fn picking_asset_warp_with_a_symbol_selected_puts_the_grid_on_it() {
    let (mut ws, _) = with_symbol();
    assert!(ws.selected.is_some());
    ws.set_tool(Tool::Warp);
    assert!(ws.warp_shown().is_some(), "the grid shows at once");
    let Content::Instance(instance) = &drawings(&ws)[0] else {
        panic!("an instance")
    };
    assert!(instance.deformer().is_some());
}

#[test]
fn a_classic_tween_goes_on_the_active_layer_even_with_something_selected_on_another() {
    let (mut ws, _) = with_symbol();
    let arm = ws.active_layer_id().expect("arm");
    ws.add_layer();
    let hand = ws.active_layer_id().expect("hand");
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(230.0, 40.0));
    ws.commit_rectangle(Pos2::new(240.0, 10.0), Pos2::new(260.0, 40.0));
    ws.set_layer_parent(hand, Some(arm));
    // Something on the arm's layer is still selected, and the hand's layer is the active one.
    ws.selected = Some(SpanRef {
        layer: arm,
        start: 0,
        element: 0,
    });
    ws.also_selected.clear();
    ws.current_layer = Some(hand);
    ws.toggle_motion_tween();
    let hand_span = ws
        .layer(hand)
        .and_then(|l| l.span_at(0))
        .expect("hand keyframe")
        .clone();
    assert_eq!(
        hand_span.tween(),
        Tween::Linear,
        "the hand's two strokes tween"
    );
    assert_eq!(hand_span.element_count(), 1, "made one symbol");
    let arm_span = ws.layer(arm).and_then(|l| l.span_at(0)).expect("arm");
    assert_eq!(arm_span.tween(), Tween::None, "the arm is left alone");
}
