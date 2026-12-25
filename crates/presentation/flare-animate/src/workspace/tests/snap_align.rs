//! Snap Align: a selection moved by the pointer lines its edges and centres up with the other
//! artwork on the frame, and the lines it lines up on are reported for the stage to draw.

use super::super::drag_preview::DragEdit;
use super::*;
use flare_tools::snap_align::{AlignSettings, Tolerance};

/// The move the held drag would make, in stage units.
fn held_move(ws: &Workspace) -> Vec2 {
    match ws.drag.and_then(|drag| ws.drag_edit(&drag)) {
        Some(DragEdit::Move(delta)) => delta,
        other => panic!("a move is held: {other:?}"),
    }
}

/// The second rectangle, selected and dragged from its middle to `to`.
fn drag_second_to(ws: &mut Workspace, to: Pos2) {
    ws.select_at(Pos2::new(120.0, 30.0), false);
    ws.begin_drag(Pos2::new(120.0, 30.0));
    ws.update_drag(to);
}

fn on(tolerance: Tolerance) -> AlignSettings {
    AlignSettings {
        enabled: true,
        tolerance,
        ..AlignSettings::default()
    }
}

#[test]
fn snap_align_is_off_by_default_so_a_move_lands_where_it_is_dropped() {
    let mut ws = two_rectangles();
    drag_second_to(&mut ws, Pos2::new(120.0, 33.0));
    assert_eq!(held_move(&ws), Vec2::new(0.0, 3.0));
    assert!(ws.snapped_move(Vec2::new(0.0, 3.0)).1.is_empty());
}

#[test]
fn a_move_within_reach_lines_the_edges_up_and_draws_the_lines() {
    let mut ws = two_rectangles();
    ws.display.align = on(Tolerance::Normal);
    // 3 down: the second's top (13) is 3 below the first's (10), and its bottom (53) 3 below 50.
    drag_second_to(&mut ws, Pos2::new(120.0, 33.0));
    assert_eq!(
        held_move(&ws),
        Vec2::ZERO,
        "the move is corrected back onto the edges"
    );
    let (_, lines) = ws.snapped_move(Vec2::new(0.0, 3.0));
    assert!(
        lines
            .iter()
            .any(|l| !l.vertical && (l.at - 10.0).abs() < 1e-3),
        "a horizontal line at the shared top: {lines:?}"
    );
}

#[test]
fn a_move_beyond_the_tolerance_is_left_as_dropped() {
    let mut ws = two_rectangles();
    ws.display.align = on(Tolerance::Close);
    // 4 down is past Close's 3 pixels.
    drag_second_to(&mut ws, Pos2::new(120.0, 34.0));
    assert_eq!(held_move(&ws), Vec2::new(0.0, 4.0));
}

#[test]
fn releasing_commits_the_snapped_move_as_one_undo_step() {
    let mut ws = two_rectangles();
    ws.display.align = on(Tolerance::Normal);
    let steps = ws.active().undo_labels().len();
    // 1 right and 3 down: the x move lines up with nothing, so it stays, and y snaps to the top.
    drag_second_to(&mut ws, Pos2::new(121.0, 33.0));
    ws.end_drag();
    assert_eq!(ws.active().undo_labels().len(), steps + 1, "one undo step");
    let placed = shape_bounds(&ws);
    assert_eq!(
        (placed.min.x, placed.min.y),
        (101.0, 10.0),
        "the released box sits on the first's top"
    );
}

#[test]
fn the_settings_survive_a_round_trip_through_the_preferences() {
    let mut ws = two_rectangles();
    ws.display.align = AlignSettings {
        enabled: true,
        edges: false,
        centers: true,
        tolerance: Tolerance::Distant,
    };
    let saved = ws.preferences();
    assert_eq!(saved.snap_align, ws.display.align);
    let mut fresh = workspace();
    fresh.apply_preferences(&saved);
    assert_eq!(fresh.display.align, saved.snap_align);
}
