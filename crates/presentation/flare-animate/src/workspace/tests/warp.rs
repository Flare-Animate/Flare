//! Asset Warp and Bend Line: a click puts a deformer on artwork, a drag of its points bends it,
//! each one undo step.

use super::*;
use flare_document::Deformer;
use glamx::DVec2;

fn click(ws: &mut Workspace, at: Pos2) {
    ws.begin_drag(at);
    ws.end_drag();
}

fn element(ws: &Workspace, frame: u32) -> Content {
    ws.document().scenes()[0].timeline().layers()[0]
        .span_at(frame)
        .map(|s| s.content().clone())
        .expect("a span")
}

fn instance_deformer(ws: &Workspace, frame: u32) -> Option<Deformer> {
    match element(ws, frame) {
        Content::Instance(instance) => instance.deformer().cloned(),
        _ => None,
    }
}

/// Where point `index` of the deformer being edited is on the stage.
fn handle(ws: &Workspace, index: usize) -> Pos2 {
    let (deformer, space) = ws.warp_shown().expect("a deformer shown");
    let p = space.transform_point2(deformer.points()[index]);
    Pos2::new(p.x as f32, p.y as f32)
}

#[test]
fn a_click_on_a_drawing_makes_it_a_symbol_with_a_grid_in_one_undo_step() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::Warp);
    (ws.springs.warp.columns, ws.springs.warp.rows) = (3, 2);
    let before = ws.active().revision();
    click(&mut ws, Pos2::new(50.0, 30.0));
    let Some(Deformer::Grid(grid)) = instance_deformer(&ws, 0) else {
        panic!("a grid on a symbol instance: {:?}", element(&ws, 0));
    };
    assert_eq!((grid.columns(), grid.rows()), (3, 2));
    assert_eq!(ws.active().revision(), before + 1, "one undo step");
    // The grid is drawn over the drawing where it is: its corners at the rectangle's.
    let corner = handle(&ws, 0);
    assert!(corner.distance(Pos2::new(10.0, 10.0)) < 1.5, "{corner:?}");
    ws.undo();
    assert!(
        matches!(element(&ws, 0), Content::Shape(_)),
        "undo gives the drawing back"
    );
}

#[test]
fn dragging_a_grid_point_bends_the_artwork_shows_it_while_held_and_is_one_undo_step() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::Warp);
    (ws.springs.warp.columns, ws.springs.warp.rows) = (2, 2);
    click(&mut ws, Pos2::new(50.0, 30.0));
    // The bottom right corner, point 3, pulled 20 right and 10 down.
    let from = handle(&ws, 3);
    let before = ws.active().revision();
    ws.begin_drag(from);
    ws.update_drag(from + Vec2::new(20.0, 10.0));
    let (_, shown) = ws
        .previewed_document()
        .expect("the stage shows the bend while held");
    let Some(Content::Instance(held)) = shown.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .map(|s| s.content().clone())
    else {
        panic!("an instance");
    };
    let was = instance_deformer(&ws, 0).expect("grid").points()[3];
    assert!(
        held.deformer().expect("grid").points()[3].distance(was + DVec2::new(20.0, 10.0)) < 1e-3
    );
    ws.end_drag();
    assert_eq!(ws.active().revision(), before + 1, "one undo step");
    let now = instance_deformer(&ws, 0).expect("grid").points()[3];
    assert!(now.distance(was + DVec2::new(20.0, 10.0)) < 1e-3, "{now:?}");
    assert!(handle(&ws, 3).distance(from + Vec2::new(20.0, 10.0)) < 1e-3);
    // Straighten puts it back at rest; Remove takes it off.
    ws.warp_reset(false);
    assert!(instance_deformer(&ws, 0).expect("grid").is_rest());
    ws.warp_reset(true);
    assert_eq!(instance_deformer(&ws, 0), None);
}

#[test]
fn on_the_whole_keyframe_the_drawing_stays_a_drawing_and_the_keyframe_bends() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::Warp);
    ws.springs.warp.on_keyframe = true;
    click(&mut ws, Pos2::new(50.0, 30.0));
    assert!(matches!(element(&ws, 0), Content::Shape(_)));
    let span = ws.document().scenes()[0].timeline().layers()[0]
        .span_at(0)
        .expect("span")
        .clone();
    assert!(matches!(span.deformer(), Some(Deformer::Grid(_))));
}

#[test]
fn a_bend_line_goes_on_the_keyframe_a_frame_shows_and_is_drawn_on_all_its_frames() {
    let mut ws = workspace();
    rect(&mut ws);
    for _ in 0..3 {
        ws.perform(MenuAction::InsertFrame);
    }
    ws.set_frame(2);
    ws.set_tool(Tool::BendLine);
    click(&mut ws, Pos2::new(50.0, 30.0));
    // Frame 2 shows the keyframe at 0, which is not tweened: that keyframe bends, as a move or
    // a turn there would change it.
    let Some(Deformer::Bend(bend)) = instance_deformer(&ws, 0) else {
        panic!("a bend line: {:?}", element(&ws, 0));
    };
    assert_eq!(bend.points().len(), ws.springs.warp.points);
    assert!(ws.warp_shown().is_some(), "drawn on frame 2");
    ws.set_frame(0);
    assert!(ws.warp_shown().is_some(), "and on frame 0");
}
