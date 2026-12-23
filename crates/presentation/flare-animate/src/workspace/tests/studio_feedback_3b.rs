//! The studio's later notes in the third round: merged drawing worked on in parts, Smooth, and a
//! layer shown as outlines.

use super::*;

#[test]
fn a_box_across_merged_drawing_selects_the_part_inside_as_one_undo_step() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
    assert_eq!(drawing_count(&ws), 1);
    ws.lasso = vec![
        Pos2::new(50.0, -10.0),
        Pos2::new(150.0, -10.0),
        Pos2::new(150.0, 110.0),
        Pos2::new(50.0, 110.0),
    ];
    ws.finish_lasso(false);
    assert_eq!(drawing_count(&ws), 2, "cut in two");
    assert_eq!(ws.selection_all().len(), 1, "the part inside is selected");
    // Smooth now has a shape to work on.
    assert!(ws.is_enabled(MenuAction::SmoothShape));
    ws.perform(MenuAction::SmoothShape);
    let smooth = drawings(&ws).iter().any(|d| {
        matches!(d, Content::Shape(s) if s.path().iter().any(|p| matches!(p, flare_document::PathSegment::CubicTo(..))))
    });
    assert!(smooth, "the selected part is curves now");
    ws.undo();
    ws.undo();
    assert_eq!(drawing_count(&ws), 1, "each step undoes on its own");
}

#[test]
fn smooth_needs_a_selected_shape() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.clear_selection();
    assert!(!ws.is_enabled(MenuAction::SmoothShape));
}

#[test]
fn a_click_on_a_layers_color_square_shows_it_as_outlines() {
    let mut ws = workspace();
    rect(&mut ws);
    let layer = ws.active_layer_id().expect("layer");
    assert!(ws.outlined_sheets().is_empty());
    ws.toggle_layer_outlined(layer);
    assert!(ws.is_layer_outlined(layer));
    assert_eq!(ws.outlined_sheets(), vec![1]);
    ws.toggle_layer_outlined(layer);
    assert!(ws.outlined_sheets().is_empty());
}
