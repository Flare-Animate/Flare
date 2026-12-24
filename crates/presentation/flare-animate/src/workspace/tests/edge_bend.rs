//! Dragging the edge of merged drawing with the Selection tool bends it: the stage shows the
//! bend while it is held, the release is one undo step, a drawing object is picked instead, and
//! a cancelled drag changes nothing.

use super::*;
use crate::workspace::tools::edge_bend::ReshapeMark;

fn merged_square(ws: &mut Workspace) {
    ws.paint.object_drawing = false;
    ws.commit_rectangle(Pos2::new(10.0, 10.0), Pos2::new(110.0, 110.0));
    ws.selected = None;
    ws.also_selected.clear();
    ws.set_tool(Tool::Select);
}

fn path_len(ws: &Workspace) -> usize {
    match &drawings(ws)[0] {
        Content::Shape(s) => s.path().len(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn dragging_a_merged_edge_curves_it_with_a_preview_and_one_undo_step() {
    let mut ws = workspace();
    merged_square(&mut ws);
    let steps = ws.active().undo_labels().count();
    let before = path_len(&ws);
    ws.begin_drag(Pos2::new(60.0, 10.0));
    assert!(
        ws.selected.is_none(),
        "the edge was taken, not the shape picked"
    );
    ws.update_drag(Pos2::new(60.0, -30.0));
    let (_, shown) = ws.previewed_document().expect("a preview of the bend");
    assert_ne!(&*shown, ws.document());
    assert_eq!(path_len(&ws), before, "nothing committed yet");
    ws.end_drag();
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    let bent = drawings(&ws);
    assert!(
        matches!(&bent[0], Content::Shape(s) if s.path().iter().any(|p| matches!(p, flare_document::PathSegment::CubicTo(..))))
    );
    ws.undo();
    assert_eq!(path_len(&ws), before);
}

#[test]
fn a_cancelled_drag_a_drawing_object_and_a_miss_leave_the_drawing_alone() {
    let mut ws = workspace();
    merged_square(&mut ws);
    let before = ws.document().clone();
    ws.begin_drag(Pos2::new(60.0, 10.0));
    ws.update_drag(Pos2::new(60.0, -30.0));
    ws.cancel_drag();
    ws.end_drag();
    assert_eq!(ws.document(), &before, "cancelled");
    // Far from every edge: an ordinary press, which picks what is there.
    ws.begin_drag(Pos2::new(60.0, 60.0));
    ws.end_drag();
    assert_eq!(ws.document(), &before, "a miss bends nothing");

    let mut objects = workspace();
    rect(&mut objects); // a drawing object
    objects.set_tool(Tool::Select);
    let untouched = objects.document().clone();
    objects.begin_drag(Pos2::new(60.0, 10.0));
    objects.update_drag(Pos2::new(60.0, -30.0));
    objects.end_drag();
    assert_ne!(objects.document(), &untouched, "an object moves as a whole");
    assert_eq!(path_len(&objects), 5, "and keeps its outline");
}

/// Draws a line with the Line tool, as a drag does.
fn draw_line(ws: &mut Workspace, from: Pos2, to: Pos2) {
    ws.set_tool(Tool::Line);
    ws.begin_drag(from);
    ws.update_drag(to);
    ws.end_drag();
}

fn line_ends(content: &Content) -> Vec<Pos2> {
    let Content::Shape(shape) = content else {
        panic!("{content:?}");
    };
    shape
        .path()
        .iter()
        .filter_map(|s| match s {
            flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
                Some(Pos2::new(p.as_vec().x as f32, p.as_vec().y as f32))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_line_drawn_from_near_the_end_of_another_joins_it_and_the_joint_drags_both() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    // A body, then an arm started a little off the body's end: it starts on the end.
    draw_line(&mut ws, Pos2::new(100.0, 20.0), Pos2::new(100.0, 120.0));
    draw_line(&mut ws, Pos2::new(103.0, 118.0), Pos2::new(160.0, 170.0));
    let lines = drawings(&ws);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(line_ends(&lines[1])[0], Pos2::new(100.0, 120.0), "joined");

    ws.set_tool(Tool::Select);
    let steps = ws.active().undo_labels().count();
    ws.update_reshape_mark(Some(Pos2::new(101.0, 121.0)));
    assert_eq!(ws.reshape_mark(), Some(ReshapeMark::Corner));
    ws.begin_drag(Pos2::new(101.0, 121.0));
    assert!(
        ws.selected.is_none(),
        "the corner was taken, not a line picked"
    );
    ws.update_drag(Pos2::new(131.0, 111.0));
    assert!(
        ws.previewed_document().is_some(),
        "the move is shown while held"
    );
    ws.end_drag();
    assert_eq!(
        ws.active().undo_labels().count(),
        steps + 1,
        "one undo step"
    );
    let moved = drawings(&ws);
    // The corner moved as far as the pointer did, not to the pointer.
    assert_eq!(
        line_ends(&moved[0]),
        vec![Pos2::new(100.0, 20.0), Pos2::new(130.0, 110.0)]
    );
    assert_eq!(
        line_ends(&moved[1]),
        vec![Pos2::new(130.0, 110.0), Pos2::new(160.0, 170.0)]
    );
    ws.undo();
    assert_eq!(line_ends(&drawings(&ws)[1])[0], Pos2::new(100.0, 120.0));
}

#[test]
fn the_pointer_shows_a_corner_at_an_end_a_curve_along_a_line_and_nothing_elsewhere() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    draw_line(&mut ws, Pos2::new(20.0, 50.0), Pos2::new(220.0, 50.0));
    ws.set_tool(Tool::Select);
    let mark = |ws: &mut Workspace, x: f32, y: f32| {
        ws.update_reshape_mark(Some(Pos2::new(x, y)));
        ws.reshape_mark()
    };
    assert_eq!(mark(&mut ws, 218.0, 51.0), Some(ReshapeMark::Corner));
    assert_eq!(mark(&mut ws, 120.0, 52.0), Some(ReshapeMark::Curve));
    assert_eq!(mark(&mut ws, 120.0, 90.0), None);
    assert_eq!(ReshapeMark::Corner.icon(), "pointer-corner");
    assert_eq!(ReshapeMark::Curve.icon(), "pointer-curve");
    for icon in ["pointer-corner", "pointer-curve"] {
        assert!(flare_ui::icons::exists(icon), "{icon} is embedded");
    }
    // Over what is selected a press moves the selection, so no mark.
    ws.begin_drag(Pos2::new(120.0, 50.0));
    ws.end_drag();
    ws.select_at(Pos2::new(120.0, 50.0), false);
    assert!(ws.selected.is_some());
    assert_eq!(mark(&mut ws, 120.0, 51.0), None);
    // Another tool, or no pointer, shows none.
    ws.selected = None;
    assert_eq!(mark(&mut ws, 120.0, 51.0), Some(ReshapeMark::Curve));
    ws.update_reshape_mark(None);
    assert_eq!(ws.reshape_mark(), None);
    ws.set_tool(Tool::Pen);
    assert_eq!(mark(&mut ws, 120.0, 51.0), None);
}

#[test]
fn the_line_tool_does_not_snap_out_of_reach_and_no_other_tool_snaps() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    draw_line(&mut ws, Pos2::new(100.0, 20.0), Pos2::new(100.0, 120.0));
    draw_line(&mut ws, Pos2::new(130.0, 118.0), Pos2::new(160.0, 170.0));
    assert_eq!(
        line_ends(&drawings(&ws)[1])[0],
        Pos2::new(130.0, 118.0),
        "too far to join"
    );
    ws.set_tool(Tool::Select);
    assert_eq!(
        ws.line_joint(Pos2::new(101.0, 119.0)),
        Pos2::new(101.0, 119.0),
        "only the Line tool snaps"
    );
}

#[test]
fn a_line_reaches_twice_a_handle_for_a_joint_and_the_stage_rings_it_before_and_during_the_drag() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    draw_line(&mut ws, Pos2::new(100.0, 20.0), Pos2::new(100.0, 120.0));
    let reach = ws.handle_radius;
    // Further off than a handle's width, as a hand misses by; still in reach.
    let near = Pos2::new(100.0 + reach * 1.5, 120.0);
    ws.set_tool(Tool::Line);
    ws.pointer_stage = Some(near);
    assert_eq!(
        ws.line_joint_rings(),
        vec![Pos2::new(100.0, 120.0)],
        "ringed before the press"
    );
    ws.pointer_stage = Some(Pos2::new(100.0 + reach * 3.0, 120.0));
    assert!(
        ws.line_joint_rings().is_empty(),
        "nothing in reach, no ring"
    );
    ws.begin_drag(near);
    ws.update_drag(Pos2::new(100.0 + reach * 1.5, 20.0));
    assert_eq!(
        ws.line_joint_rings(),
        vec![Pos2::new(100.0, 120.0), Pos2::new(100.0, 20.0)],
        "the start it took and the end it will land on"
    );
    ws.end_drag();
    assert_eq!(
        line_ends(&drawings(&ws)[1]),
        vec![Pos2::new(100.0, 120.0), Pos2::new(100.0, 20.0)]
    );
    ws.set_tool(Tool::Select);
    ws.pointer_stage = Some(near);
    assert!(ws.line_joint_rings().is_empty(), "only the Line tool rings");
}

#[test]
fn a_press_on_a_line_that_hardly_moves_picks_it_so_its_width_can_be_changed() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    draw_line(&mut ws, Pos2::new(20.0, 50.0), Pos2::new(220.0, 50.0));
    ws.set_tool(Tool::Select);
    ws.selected = None;
    let before = ws.document().clone();
    // The window system called it a drag: a trackpad press that moved a point.
    for (from, to) in [
        ((120.0, 50.0), (121.0, 50.0)),
        ((219.0, 50.0), (219.0, 51.0)),
    ] {
        ws.selected = None;
        ws.begin_drag(Pos2::new(from.0, from.1));
        ws.update_drag(Pos2::new(to.0, to.1));
        assert!(
            ws.previewed_document().is_none(),
            "no reshape shown for a click"
        );
        ws.end_drag();
        assert_eq!(ws.document(), &before, "nothing reshaped");
        assert!(ws.selected.is_some(), "the line is picked");
    }
    // A real drag still reshapes.
    ws.selected = None;
    ws.begin_drag(Pos2::new(120.0, 50.0));
    ws.update_drag(Pos2::new(120.0, 20.0));
    ws.end_drag();
    assert_ne!(ws.document(), &before);
}

#[test]
fn a_line_snaps_to_the_middle_and_selecting_the_chain_stops_at_a_gap() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    draw_line(&mut ws, Pos2::new(100., 20.), Pos2::new(100., 220.));
    draw_line(&mut ws, Pos2::new(104., 120.), Pos2::new(200., 120.));
    draw_line(&mut ws, Pos2::new(200., 120.), Pos2::new(225., 180.));
    draw_line(&mut ws, Pos2::new(300., 120.), Pos2::new(375., 180.));
    let lines = drawings(&ws);
    assert_eq!(lines.len(), 5);
    assert_eq!(line_ends(&lines[2])[0], Pos2::new(100., 120.));
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(100., 50.), false);
    let hit = ws.selected.expect("one segment");
    let others =
        flare_tools::selection::connected(ws.document(), ws.scene_id().expect("scene"), hit)
            .expect("chain");
    assert_eq!(others.len(), 3);
    assert!(
        others
            .iter()
            .all(|s| s.element < 4 && s.element != hit.element)
    );
}

#[test]
fn only_merged_selection_gets_dots_and_they_stay_in_the_view() {
    let mut ws = workspace();
    merged_square(&mut ws);
    ws.select_at(Pos2::new(50., 50.), false);
    let clip = Rect::from_min_max(Pos2::new(30., 40.), Pos2::new(80., 75.));
    let mesh = ws.selection_dots(clip, Pos2::ZERO, 1.).expect("fill");
    assert!(mesh.vertices.len() >= 200);
    assert!(
        mesh.vertices
            .iter()
            .all(|v| clip.expand(1.).contains(v.pos))
    );
    ws.set_tool(Tool::FreeTransform);
    assert!(ws.selection_dots(clip, Pos2::ZERO, 1.).is_none());
    let mut objects = workspace();
    rect(&mut objects);
    objects.set_tool(Tool::Select);
    objects.select_at(Pos2::new(50., 30.), false);
    assert!(objects.selection_dots(clip, Pos2::ZERO, 1.).is_none());
}

#[test]
fn a_nudged_endpoint_snaps_across_a_subpixel_gap_and_can_leave_again() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_color = Color32::BLACK;
    ws.set_tool(Tool::Line);
    let step = 1. / ws.stage_scale();
    let x = 100. + 1.25 * step;
    ws.commit_shape(Tool::Line, Pos2::new(x, 20.), Pos2::new(x, 220.));
    ws.commit_shape(Tool::Line, Pos2::new(20., 120.), Pos2::new(100., 120.));
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(60., 120.), false);
    ws.set_tool(Tool::Subselection);
    assert!(ws.select_anchor_at(Pos2::new(100., 120.)));
    let before = ws.document().clone();
    ws.nudge_selection(1, 0, false);
    assert_eq!(ws.anchor_points()[1].1, Pos2::new(x, 120.));
    ws.nudge_selection(-1, 0, false);
    assert!((ws.anchor_points()[1].1.x - (x - step)).abs() < 0.001);
    ws.undo();
    ws.undo();
    assert_eq!(ws.document(), &before);
}
