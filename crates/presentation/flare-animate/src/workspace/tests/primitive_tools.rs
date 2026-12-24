//! The Rectangle and Oval Primitive tools in the workspace: a drag draws a primitive (one undo step),
//! and a drag on one of its handles, with the Select tool, changes its corner or angle as it is
//! held and commits it on release.
#![allow(clippy::expect_used)]

use super::*;
use flare_document::Primitive;
use flare_tools::primitive::Handle;

/// The primitive the first drawing is, when it is one.
fn primitive_of(ws: &Workspace) -> Option<Primitive> {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => shape.live_primitive(),
        _ => None,
    }
}

#[test]
fn dragging_the_rectangle_primitive_tool_draws_a_primitive_in_one_step() {
    let mut ws = workspace();
    ws.set_tool(Tool::RectanglePrimitive);
    let steps = ws.active().undo_labels().count();
    ws.begin_drag(Pos2::new(10.0, 10.0));
    ws.update_drag(Pos2::new(110.0, 60.0));
    ws.end_drag();
    assert_eq!(
        primitive_of(&ws),
        Some(Primitive::Rect {
            w: 100.0,
            h: 50.0,
            radii: [0.0; 4]
        }),
        "{:?}",
        drawings(&ws).len()
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    ws.undo();
    assert_eq!(drawing_count(&ws), 0, "undo takes the primitive back");
}

#[test]
fn dragging_the_oval_primitive_tool_draws_a_whole_closed_oval() {
    let mut ws = workspace();
    ws.set_tool(Tool::OvalPrimitive);
    ws.begin_drag(Pos2::new(10.0, 10.0));
    ws.update_drag(Pos2::new(90.0, 50.0));
    ws.end_drag();
    assert_eq!(
        primitive_of(&ws),
        Some(Primitive::Oval {
            w: 80.0,
            h: 40.0,
            start: 0.0,
            end: 0.0,
            inner: 0.0,
            closed: true
        })
    );
}

#[test]
fn a_corner_handle_rounds_the_corner_as_it_is_held_and_one_undo_step_on_release() {
    let mut ws = workspace();
    ws.set_tool(Tool::RectanglePrimitive);
    ws.begin_drag(Pos2::new(10.0, 10.0));
    ws.update_drag(Pos2::new(110.0, 60.0));
    ws.end_drag();
    ws.set_tool(Tool::Select);
    ws.selected = Some(drawing_ref(&ws, 1));
    let corner = ws
        .primitive_handles()
        .into_iter()
        .find(|h| h.handle == Handle::Corner(0))
        .expect("the top-left handle is shown");
    assert!(
        corner.at.distance(glamx::DVec2::new(10.0, 10.0)) < 1e-6,
        "{:?}",
        corner.at
    );
    let steps = ws.active().undo_labels().count();
    let grab = Pos2::new(corner.at.x as f32, corner.at.y as f32);
    ws.begin_drag(grab);
    assert!(ws.primitive_held(), "the press took the handle");
    ws.update_drag(Pos2::new(grab.x + 4.0, grab.y + 4.0));
    assert_eq!(
        ws.active().undo_labels().count(),
        steps,
        "nothing is committed while held"
    );
    ws.end_drag();
    assert!(!ws.primitive_held());
    assert_eq!(
        ws.active().undo_labels().count(),
        steps + 1,
        "one step on release"
    );
    match primitive_of(&ws) {
        Some(Primitive::Rect { radii, .. }) => {
            assert!(radii[0] > 0.0, "the corner is rounded: {radii:?}");
            assert_eq!(radii[1..], [0.0; 3], "the other corners are square");
        }
        other => panic!("a rectangle primitive: {other:?}"),
    }
}

#[test]
fn break_apart_makes_a_primitive_an_ordinary_drawing_object_with_the_same_outline() {
    let mut ws = workspace();
    ws.commit_shape(
        Tool::RectanglePrimitive,
        Pos2::new(10.0, 10.0),
        Pos2::new(110.0, 60.0),
    );
    let before = match drawings(&ws).first() {
        Some(Content::Shape(shape)) => shape.path().to_vec(),
        _ => panic!("a shape"),
    };
    ws.selected = Some(drawing_ref(&ws, 1));
    ws.break_apart_selection();
    match drawings(&ws).first() {
        Some(Content::Shape(shape)) => {
            assert_eq!(shape.path(), before.as_slice(), "the same outline");
            assert_eq!(shape.live_primitive(), None, "no longer a primitive");
            assert!(
                !shape.is_merged(),
                "still a drawing object, not simple drawing"
            );
        }
        _ => panic!("a shape"),
    }
}

#[test]
fn a_properties_change_is_one_undo_step_and_a_refused_one_changes_nothing() {
    let mut ws = workspace();
    ws.commit_shape(
        Tool::OvalPrimitive,
        Pos2::new(10.0, 10.0),
        Pos2::new(110.0, 60.0),
    );
    let at = drawing_ref(&ws, 1);
    let steps = ws.active().undo_labels().count();
    ws.apply_change_to(
        at,
        flare_tools::primitive::Change {
            end: Some(270.0),
            inner: Some(0.4),
            ..Default::default()
        },
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    assert!(
        matches!(primitive_of(&ws), Some(Primitive::Oval { end, inner, .. }) if end == 270.0 && (inner - 0.4).abs() < 1e-9)
    );
    // An angle out of range is refused and nothing is written.
    ws.apply_change_to(
        at,
        flare_tools::primitive::Change {
            start: Some(400.0),
            ..Default::default()
        },
    );
    assert_eq!(
        ws.active().undo_labels().count(),
        steps + 1,
        "a refused change is no step"
    );
}
