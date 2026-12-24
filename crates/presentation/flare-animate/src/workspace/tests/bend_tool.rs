//! Envelope and Distort in the workspace: Modify > Transform opens the bend on the selected shape
//! and the Free Transform tool shows its handles; a drag on a handle bends the shape as it is held
//! (what is let go is what was shown), one undo step each; a selection change or an undo ends it.
#![allow(clippy::expect_used)]

use super::*;
use flare_document::PathSegment;
use flare_tools::envelope::Kind;

/// The points of the first drawing's outline, end to end.
fn points_of(ws: &Workspace) -> Vec<Pos2> {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => shape
            .path()
            .iter()
            .filter_map(|s| match s {
                PathSegment::MoveTo(q) | PathSegment::LineTo(q) | PathSegment::CubicTo(_, _, q) => {
                    Some(Pos2::new(q.as_vec().x as f32, q.as_vec().y as f32))
                }
                PathSegment::Close => None,
            })
            .collect(),
        _ => panic!("a shape expected"),
    }
}

/// Whether some point of `points` is within a hair of `at`.
fn has_point(points: &[Pos2], at: Pos2) -> bool {
    points.iter().any(|p| p.distance(at) < 1e-3)
}

/// A rectangle from (10, 10) to (110, 60), selected, with nothing else open.
fn selected_rect() -> Workspace {
    let mut ws = workspace();
    rect(&mut ws);
    ws.selected = Some(drawing_ref(&ws, 1));
    ws
}

#[test]
fn an_envelope_corner_drag_bends_the_shape_in_one_undoable_step() {
    let mut ws = selected_rect();
    ws.open_bend(Kind::Envelope);
    assert!(ws.bend_open(), "the envelope opens on the selection");
    assert_eq!(
        ws.tool,
        Tool::FreeTransform,
        "its handles are the Free Transform tool's"
    );
    let steps = ws.active().undo_labels().count();
    // The bottom-right corner is handle 15: it goes where the pointer does.
    ws.begin_drag(Pos2::new(110.0, 60.0));
    ws.update_drag(Pos2::new(130.0, 80.0));
    ws.end_drag();
    assert!(
        has_point(&points_of(&ws), Pos2::new(130.0, 80.0)),
        "{:?}",
        points_of(&ws)
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    ws.undo();
    ws.bend_settle();
    assert!(!ws.bend_open(), "an undo ends the envelope");
    assert!(
        has_point(&points_of(&ws), Pos2::new(110.0, 60.0)),
        "{:?}",
        points_of(&ws)
    );
}

#[test]
fn a_held_handle_shows_the_bend_it_would_commit_and_commits_nothing_until_released() {
    let mut ws = selected_rect();
    ws.open_bend(Kind::Envelope);
    let revision = ws.active().revision();
    ws.begin_drag(Pos2::new(110.0, 60.0));
    ws.update_drag(Pos2::new(120.0, 70.0));
    let (_, shown) = ws.previewed_document().expect("a preview while held");
    let previewed = match shown.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .and_then(|s| s.elements().next().cloned())
    {
        Some(Content::Shape(shape)) => shape
            .path()
            .iter()
            .any(|s| matches!(s, PathSegment::LineTo(q) | PathSegment::CubicTo(_, _, q) if (q.as_vec().x - 120.0).abs() < 1e-6 && (q.as_vec().y - 70.0).abs() < 1e-6)),
        _ => false,
    };
    assert!(previewed, "the preview bends the shape to the held handle");
    assert_eq!(
        ws.active().revision(),
        revision,
        "nothing committed while held"
    );
    ws.end_drag();
    assert_ne!(ws.active().revision(), revision, "the release commits it");
}

#[test]
fn a_distortion_frame_corner_moves_exactly_and_shift_tapers_its_neighbour() {
    let mut ws = selected_rect();
    ws.open_bend(Kind::Distort);
    assert!(ws.bend_open());
    // Corner 2 is the bottom-right: dragged to (130, 80), the frame is no parallelogram, and the
    // shape's outline has that corner there.
    ws.begin_drag(Pos2::new(110.0, 60.0));
    ws.update_drag(Pos2::new(130.0, 80.0));
    ws.end_drag();
    assert!(
        has_point(&points_of(&ws), Pos2::new(130.0, 80.0)),
        "{:?}",
        points_of(&ws)
    );
    // Shift tapers: a level drag of the top-left corner moves the top-right the other way, from a
    // fresh rectangle (a bent outline's bounds are where its curves reach, not its corners).
    let mut fresh = selected_rect();
    fresh.open_bend(Kind::Distort);
    fresh.uniform_scale = true;
    fresh.begin_drag(Pos2::new(10.0, 10.0));
    fresh.update_drag(Pos2::new(20.0, 10.0));
    fresh.end_drag();
    let points = points_of(&fresh);
    assert!(has_point(&points, Pos2::new(20.0, 10.0)), "{points:?}");
    assert!(has_point(&points, Pos2::new(100.0, 10.0)), "{points:?}");
}

#[test]
fn opening_with_nothing_to_bend_opens_nothing_and_a_selection_change_ends_it() {
    let mut ws = workspace();
    ws.open_bend(Kind::Envelope);
    assert!(!ws.bend_open(), "nothing selected, nothing opens");
    rect(&mut ws);
    ws.selected = Some(drawing_ref(&ws, 1));
    ws.open_bend(Kind::Distort);
    assert!(ws.bend_open());
    ws.selected = None;
    ws.bend_settle();
    assert!(!ws.bend_open(), "a new selection ends the distortion");
}
