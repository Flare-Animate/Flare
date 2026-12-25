//! Gradient Transform in the workspace: a drag on a handle of a selected gradient moves that end of
//! the gradient as the stage shows it, one undo step; a press that misses every handle changes
//! nothing, and an end dropped on the other end is refused in words.

use super::paint_tools::at_full_size;
use super::*;
use flare_core::DocumentPoint;
use flare_tools::gradient_transform::{self as gt, Handle};

/// A gradient-filled rectangle, selected, with the tool in hand.
fn gradient_rect() -> Workspace {
    let mut ws = at_full_size();
    rect(&mut ws);
    ws.set_tool(Tool::Select);
    ws.select_all();
    ws.paint.gradient_enabled = true;
    ws.apply_gradient_to_shape(ws.selected.expect("selected"));
    ws.set_tool(Tool::GradientTransform);
    ws
}

/// The stage position of the first handle of the selected shape.
fn handle_at(ws: &Workspace, which: Handle) -> Pos2 {
    let scene = ws.scene_id().expect("scene");
    let at = ws.selected.expect("selected");
    let (_, p) = gt::handles(ws.document(), scene, at)
        .into_iter()
        .find(|(h, _)| *h == which)
        .expect("a handle");
    Pos2::new(p.x as f32, p.y as f32)
}

fn gradient_ends(ws: &Workspace) -> (DocumentPoint, DocumentPoint) {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => {
            let g = shape.gradient().expect("gradient");
            (g.from(), g.to())
        }
        _ => panic!("a shape expected"),
    }
}

#[test]
fn dragging_an_end_handle_moves_that_end_as_one_undo_step() {
    let mut ws = gradient_rect();
    let before = gradient_ends(&ws);
    let steps = ws.active().undo_labels().count();
    let grab = handle_at(&ws, Handle::End);
    ws.begin_drag(grab);
    ws.update_drag(Pos2::new(grab.x + 15.0, grab.y + 5.0));
    let (_, shown) = ws.previewed_document().expect("a preview while held");
    assert!(matches!(
        shown.scenes()[0].timeline().layers()[0].span_at(0).and_then(|s| s.elements().next().cloned()),
        Some(Content::Shape(ref s)) if s.gradient().is_some_and(|g| (g.to().as_vec().x - (grab.x as f64 + 15.0)).abs() < 1e-3)
    ));
    assert_eq!(gradient_ends(&ws), before, "nothing committed while held");
    ws.end_drag();
    let after = gradient_ends(&ws);
    assert_eq!(after.0, before.0, "the start stays where it was");
    assert!((after.1.as_vec().x - f64::from(grab.x + 15.0)).abs() < 1e-3);
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.undo();
    assert_eq!(gradient_ends(&ws), before);
}

#[test]
fn a_press_away_from_the_handles_moves_nothing() {
    let mut ws = gradient_rect();
    let before = ws.document().clone();
    ws.begin_drag(Pos2::new(400.0, 400.0));
    ws.update_drag(Pos2::new(380.0, 380.0));
    ws.end_drag();
    assert_eq!(ws.document(), &before);
}

#[test]
fn dropping_one_end_on_the_other_is_refused_and_changes_nothing() {
    let mut ws = gradient_rect();
    let before = ws.document().clone();
    let end = handle_at(&ws, Handle::End);
    let start = handle_at(&ws, Handle::Start);
    ws.begin_drag(end);
    ws.update_drag(start);
    ws.end_drag();
    assert_eq!(ws.document(), &before);
    assert!(ws.status.is_some(), "the refusal is said");
}
