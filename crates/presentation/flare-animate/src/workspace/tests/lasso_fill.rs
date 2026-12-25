//! Lasso Fill: with the mode on, a finished loop is filled with the fill colour as one new shape,
//! one undo step; with it off the loop selects what it holds as before, and a loop with no area
//! says so and changes nothing.

use super::*;

/// A square loop of side `side` at (10, 10), as the freehand lasso collects it.
fn square(side: f32) -> Vec<Pos2> {
    let mut points = Vec::new();
    for i in 0..=20 {
        let t = side * i as f32 / 20.0;
        points.push(Pos2::new(10.0 + t, 10.0));
        points.push(Pos2::new(10.0 + side, 10.0 + t));
        points.push(Pos2::new(10.0 + side - t, 10.0 + side));
        points.push(Pos2::new(10.0, 10.0 + side - t));
    }
    points
}

#[test]
fn a_loop_fills_its_area_with_the_fill_colour_as_one_undo_step() {
    let mut ws = workspace();
    ws.set_tool(Tool::Lasso);
    ws.lasso_fill = true;
    ws.paint.fill = Color32::from_rgb(0, 200, 0);
    let steps = ws.active().undo_labels().count();
    ws.lasso = square(40.0);
    ws.finish_lasso(false);
    assert_eq!(drawings(&ws).len(), 1, "one shape is drawn");
    match &drawings(&ws)[0] {
        Content::Shape(shape) => assert_eq!(shape.fill(), Rgba8::opaque(0, 200, 0)),
        other => panic!("a shape expected, got {other:?}"),
    }
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.undo();
    assert_eq!(drawing_count(&ws), 0, "the undo takes the fill away");
}

#[test]
fn without_the_mode_the_loop_selects_and_draws_nothing() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::Lasso);
    ws.lasso_fill = false;
    let drawn = drawing_count(&ws);
    ws.lasso = square(200.0);
    ws.finish_lasso(false);
    assert_eq!(drawing_count(&ws), drawn, "nothing is drawn");
    assert!(
        ws.selected.is_some(),
        "the shape inside the loop is selected"
    );
}

#[test]
fn a_loop_with_no_area_is_said_and_changes_nothing() {
    let mut ws = workspace();
    ws.set_tool(Tool::Lasso);
    ws.lasso_fill = true;
    let before = ws.document().clone();
    ws.lasso = vec![
        Pos2::new(1.0, 1.0),
        Pos2::new(5.0, 5.0),
        Pos2::new(9.0, 9.0),
    ];
    ws.finish_lasso(false);
    assert_eq!(ws.document(), &before);
    assert!(ws.status.is_some(), "the refusal is said");
}
