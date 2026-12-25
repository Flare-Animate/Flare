//! The Add, Delete and Convert Anchor Point tools on the stage.

use super::*;
use flare_document::PathSegment;

/// A workspace with the 10..110 x 10..60 rectangle selected and `tool` in hand.
fn with(tool: Tool) -> Workspace {
    let mut ws = workspace();
    rect(&mut ws);
    ws.handle_radius = 6.0;
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(50.0, 30.0), false);
    ws.set_tool(tool);
    ws
}

fn path(ws: &Workspace) -> Vec<PathSegment> {
    let scene = ws.document().scenes().first().expect("scene");
    scene
        .timeline()
        .layers()
        .iter()
        .flat_map(|layer| layer.spans())
        .find_map(|span| match span.content() {
            flare_document::Content::Shape(shape) => Some(shape.path().to_vec()),
            _ => None,
        })
        .expect("the shape is still there")
}

fn points(ws: &Workspace) -> usize {
    ws.anchor_points().len()
}

#[test]
fn the_add_tool_puts_a_point_on_the_outline_where_it_is_clicked_as_one_undo_step() {
    let mut ws = with(Tool::AddAnchor);
    assert_eq!(points(&ws), 4);
    // Away from every edge nothing is added.
    ws.anchor_click(Pos2::new(60.0, 30.0));
    assert_eq!(points(&ws), 4);
    // The top edge runs at y = 10.
    ws.anchor_click(Pos2::new(60.0, 11.0));
    assert_eq!(points(&ws), 5);
    ws.undo();
    assert_eq!(points(&ws), 4, "one undo step");
    ws.redo();
    assert_eq!(points(&ws), 5);
}

#[test]
fn the_delete_tool_takes_out_the_clicked_point_and_says_why_it_cannot_leave_too_few() {
    let mut ws = with(Tool::DeleteAnchor);
    ws.anchor_click(Pos2::new(110.0, 60.0));
    assert_eq!(points(&ws), 3, "the bottom-right corner is gone");
    ws.anchor_click(Pos2::new(110.0, 10.0));
    assert_eq!(points(&ws), 3, "a closed shape keeps three");
    assert!(ws.status().is_some_and(|s| s.contains("keeps at least")));
    ws.undo();
    assert_eq!(points(&ws), 4);
    // A click that is near no point deletes nothing.
    ws.anchor_click(Pos2::new(60.0, 30.0));
    assert_eq!(points(&ws), 4);
}

#[test]
fn the_convert_tool_makes_a_corner_smooth_by_a_drag_and_clicking_a_straight_corner_does_nothing() {
    let mut ws = with(Tool::ConvertAnchor);
    let revision = ws.active().revision();
    ws.anchor_click(Pos2::new(110.0, 10.0));
    assert_eq!(
        ws.active().revision(),
        revision,
        "a straight corner has no handles to pull in"
    );
    // Dragging from the top-right corner pulls a handle out of it.
    ws.begin_drag(Pos2::new(110.0, 10.0));
    assert!(ws.anchor_drag.is_some());
    ws.update_drag(Pos2::new(130.0, 10.0));
    ws.end_drag();
    let path = path(&ws);
    assert!(
        matches!(path[1], PathSegment::CubicTo(..)) && matches!(path[2], PathSegment::CubicTo(..)),
        "both edges at the corner are curves now: {path:?}"
    );
    // Clicking it now pulls the handles back in.
    ws.anchor_click(Pos2::new(110.0, 10.0));
    let path = self::path(&ws);
    let (PathSegment::CubicTo(_, c2, p), PathSegment::CubicTo(c1, _, _)) = (path[1], path[2])
    else {
        panic!("curves");
    };
    assert_eq!((c2, c1), (p, p));
    // Escape drops a drag.
    ws.begin_drag(Pos2::new(110.0, 60.0));
    ws.update_drag(Pos2::new(200.0, 200.0));
    ws.cancel_drag();
    ws.end_drag();
    assert!(matches!(self::path(&ws)[3], PathSegment::LineTo(_)));
}

#[test]
fn a_click_on_another_shape_selects_it_and_the_tools_are_in_the_strip_with_their_keys() {
    let mut ws = with(Tool::AddAnchor);
    ws.select_at(Pos2::new(900.0, 900.0), false);
    assert!(ws.selected.is_none());
    ws.anchor_click(Pos2::new(60.0, 30.0));
    assert!(
        ws.selected.is_some(),
        "the shape under the click is selected"
    );
    for (key, tool) in [
        (Key::Equals, Tool::AddAnchor),
        (Key::Minus, Tool::DeleteAnchor),
        (Key::C, Tool::ConvertAnchor),
    ] {
        assert!(TOOL_KEYS.contains(&(key, tool)));
    }
    for tool in [Tool::AddAnchor, Tool::DeleteAnchor, Tool::ConvertAnchor] {
        ws.set_tool(tool);
        assert_eq!(ws.tool, tool);
        assert!(!ws.tool_hint().is_empty());
    }
}

#[test]
fn delete_with_a_point_chosen_by_subselection_takes_out_that_point_and_not_the_shape() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws); // 10..110 x 10..60
    ws.handle_radius = 6.0;
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(50.0, 30.0), false);
    ws.set_tool(Tool::Subselection);
    assert_eq!(points(&ws), 4);
    // Away from every point nothing is chosen.
    assert!(!ws.select_anchor_at(Pos2::new(60.0, 30.0)));
    assert!(
        ws.select_anchor_at(Pos2::new(111.0, 61.0)),
        "the bottom-right corner"
    );
    pass(
        &mut ws,
        &ctx,
        input(0.1, vec![key(Key::Delete, Modifiers::NONE)]),
    );
    assert_eq!(points(&ws), 3, "the point went");
    assert!(ws.selected.is_some(), "the shape stayed");
    ws.undo();
    assert_eq!(points(&ws), 4, "one undo step");
    // Backspace does the same.
    assert!(ws.select_anchor_at(Pos2::new(110.0, 10.0)));
    pass(
        &mut ws,
        &ctx,
        input(0.2, vec![key(Key::Backspace, Modifiers::NONE)]),
    );
    assert_eq!(points(&ws), 3);
    // With no point chosen, Delete is what it was: the shape goes.
    ws.undo();
    ws.selected_anchor = None;
    pass(
        &mut ws,
        &ctx,
        input(0.3, vec![key(Key::Delete, Modifiers::NONE)]),
    );
    assert!(ws.selected.is_none(), "the shape is deleted");
}

#[test]
fn a_chosen_point_that_the_shape_no_longer_has_is_not_deleted_blindly() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.handle_radius = 6.0;
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(50.0, 30.0), false);
    ws.set_tool(Tool::Subselection);
    assert!(ws.select_anchor_at(Pos2::new(111.0, 61.0)));
    // Another edit comes in between.
    ws.set_tool(Tool::AddAnchor);
    ws.anchor_click(Pos2::new(60.0, 11.0));
    ws.set_tool(Tool::Subselection);
    assert_eq!(points(&ws), 5);
    // The point chosen before the edit is not used: nothing is taken out by its old index.
    assert!(!ws.delete_selected_anchor());
    assert_eq!(points(&ws), 5);
}

#[test]
fn dragging_a_control_previews_the_curve_and_can_be_cancelled_or_undone() {
    let mut ws = with(Tool::ConvertAnchor);
    ws.begin_drag(Pos2::new(110., 10.));
    ws.update_drag(Pos2::new(130., 10.));
    ws.end_drag();
    ws.set_tool(Tool::Subselection);
    assert!(ws.select_anchor_at(Pos2::new(110., 10.)));
    let handles = ws.curve_handles();
    assert_eq!(handles.len(), 2);
    let before = path(&ws);
    let tip = handles[0].at;
    let target = tip + Vec2::new(5., 20.);
    ws.begin_drag(tip);
    ws.update_drag(target);
    let (_, preview) = ws.previewed_document().expect("live control");
    assert_ne!(preview.as_ref(), ws.document());
    ws.cancel_drag();
    ws.end_drag();
    assert_eq!(path(&ws), before);
    ws.begin_drag(tip);
    ws.update_drag(target);
    ws.end_drag();
    assert_eq!(ws.document(), preview.as_ref());
    let PathSegment::CubicTo(_, control, anchor) = path(&ws)[1] else {
        panic!("curve")
    };
    assert_eq!(
        control.as_vec(),
        DVec2::new(target.x as f64, target.y as f64)
    );
    assert_eq!(anchor.as_vec(), DVec2::new(110., 10.));
    ws.active_mut().undo();
    assert_eq!(path(&ws), before);
}

#[test]
fn repeated_arrow_nudges_move_only_the_selected_anchor() {
    let mut ws = with(Tool::Subselection);
    assert!(ws.select_anchor_at(Pos2::new(110., 10.)));
    let before = ws.anchor_points();
    ws.nudge_selection(1, 0, false);
    ws.nudge_selection(1, 0, true);
    let after = ws.anchor_points();
    assert!(((after[1].1.x - before[1].1.x) * ws.stage_scale() - 11.).abs() < 0.001);
    assert_eq!(before[0], after[0]);
    assert_eq!(before[2..], after[2..]);
}

#[test]
fn the_subselection_tool_shows_and_drags_the_handles_of_a_curved_point() {
    let mut ws = with(Tool::ConvertAnchor);
    // Pull the top-right corner out into a smooth point.
    ws.begin_anchor_drag(Pos2::new(110.0, 10.0));
    ws.update_anchor_drag(Pos2::new(130.0, 10.0));
    ws.end_anchor_drag(false);
    ws.set_tool(Tool::Subselection);
    assert!(ws.curve_handles().is_empty(), "no point chosen yet");
    assert!(ws.select_anchor_at(Pos2::new(110.0, 10.0)));
    let handles = ws.curve_handles();
    assert_eq!(handles.len(), 2, "{handles:?}");
    let before = path(&ws);
    let grabbed = handles[0].at;
    ws.begin_anchor_drag(grabbed);
    ws.update_anchor_drag(grabbed + egui::vec2(0.0, 15.0));
    ws.end_anchor_drag(false);
    assert_ne!(path(&ws), before, "the curve changed");
    assert_eq!(ws.curve_handles().len(), 2, "the point stays chosen");
    let moved = ws
        .curve_handles()
        .into_iter()
        .find(|h| h.grip == handles[0].grip)
        .expect("the handle");
    assert!((moved.at - (grabbed + egui::vec2(0.0, 15.0))).length() < 1e-3);
    ws.undo();
    assert_eq!(path(&ws), before, "one undo step");
}
