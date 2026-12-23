//! Modify > Shape > Expand Fill and Soften Fill Edges on the selection: a drawn square grows as
//! one undo step, the commands are offered only with a shape selected, and nothing selected says so.

use super::*;
use flare_document::PathSegment;

/// The lowest x of a shape's path (its control points included, which a curve stays inside).
fn min_x(content: &Content) -> f64 {
    let Content::Shape(shape) = content else {
        panic!("a shape");
    };
    shape
        .path()
        .iter()
        .filter_map(|segment| match segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => Some(p.as_vec().x),
            PathSegment::CubicTo(a, b, p) => Some(a.as_vec().x.min(b.as_vec().x).min(p.as_vec().x)),
            PathSegment::Close => None,
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn expand_fill_grows_the_selected_square_as_one_undo_step() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
    assert_eq!(drawing_count(&ws), 1);
    let before = min_x(&drawings(&ws)[0]);
    ws.select_all();
    assert!(ws.is_enabled(MenuAction::ExpandFill));
    ws.perform(MenuAction::ExpandFill);
    let after = min_x(&drawings(&ws)[0]);
    assert!(
        after < before - 3.0,
        "grew by the menu's 4 units: {before} to {after}"
    );
    ws.undo();
    assert!(
        (min_x(&drawings(&ws)[0]) - before).abs() < 1e-6,
        "one undo step takes it back"
    );
}

#[test]
fn soften_fill_edges_puts_bands_round_the_square_as_one_undo_step() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
    ws.select_all();
    ws.perform(MenuAction::SoftenFillEdges);
    // The core and the bands are drawn as separate shapes in the same keyframe.
    assert!(drawing_count(&ws) > 1, "bands were made");
    ws.undo();
    assert_eq!(drawing_count(&ws), 1, "one undo step takes the bands back");
}

#[test]
fn the_shape_commands_need_a_selection_and_a_shape_with_a_line_to_convert() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
    ws.clear_selection();
    // Greyed out with nothing selected: the command does nothing at all.
    assert!(!ws.is_enabled(MenuAction::ExpandFill));
    ws.perform(MenuAction::ExpandFill);
    assert_eq!(drawing_count(&ws), 1, "nothing changed");
    // A selected fill has no line to convert: the command says what it needs.
    ws.select_all();
    assert!(ws.is_enabled(MenuAction::ConvertLinesToFills));
    ws.perform(MenuAction::ConvertLinesToFills);
    assert!(
        ws.status().is_some_and(|m| m.contains("Select shapes")),
        "{:?}",
        ws.status()
    );
    assert_eq!(drawing_count(&ws), 1, "nothing changed");
}
