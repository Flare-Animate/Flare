//! The stroke style badge and the Pencil's modes, Object Drawing on every drawing tool, and the
//! stick figure.

use super::*;
use flare_document::PathSegment;
use flare_tools::stroke_mode::{PencilMode, StrokeStyle};

/// Drags the Pencil round a quarter circle with the mouse and returns the line it committed.
fn arc(ws: &mut Workspace) -> Shape {
    ws.set_tool(Tool::Pencil);
    let ctx = egui::Context::default();
    run(ws, &ctx, 0.0);
    run(ws, &ctx, 0.1);
    let button = |at, pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let point = |i: u32| {
        let a = i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
        Pos2::new(400.0 + 100.0 * a.sin(), 500.0 - 100.0 * a.cos())
    };
    pass(ws, &ctx, input(0.2, vec![Event::PointerMoved(point(0))]));
    pass(ws, &ctx, input(0.3, vec![button(point(0), true)]));
    let mut time = 0.3;
    for i in 1..=12 {
        time += 0.02;
        pass(ws, &ctx, input(time, vec![Event::PointerMoved(point(i))]));
    }
    pass(ws, &ctx, input(time + 0.02, vec![button(point(12), false)]));
    assert_eq!(drawing_count(ws), 1, "the line was committed");
    drawn_shape(ws, 1)
}

fn counts(shape: &Shape) -> (usize, usize) {
    let path = shape.path();
    let cubics = path
        .iter()
        .filter(|s| matches!(s, PathSegment::CubicTo(..)))
        .count();
    (path.len(), cubics)
}

#[test]
fn the_badge_follows_the_tool_the_pencil_mode_and_shift() {
    let mut ws = workspace();
    ws.set_tool(Tool::Select);
    assert_eq!(ws.stroke_style(), None);
    ws.set_tool(Tool::Rectangle);
    assert_eq!(ws.stroke_style(), None);
    ws.set_tool(Tool::Line);
    assert_eq!(ws.stroke_style(), Some(StrokeStyle::Straight));
    ws.set_tool(Tool::Brush);
    assert_eq!(ws.stroke_style(), Some(StrokeStyle::Brush));
    ws.set_tool(Tool::Pencil);
    for mode in PencilMode::ALL {
        ws.paint.pencil_mode = mode;
        assert_eq!(ws.stroke_style(), Some(mode.style()));
    }
    ws.paint.pencil_mode = PencilMode::Ink;
    ws.paint.straight_held = true;
    assert_eq!(ws.stroke_style(), Some(StrokeStyle::Straight), "Shift");
    ws.paint.straight_held = false;
    ws.paint.straight_edge = true;
    ws.set_tool(Tool::Brush);
    assert_eq!(ws.stroke_style(), Some(StrokeStyle::Straight));
}

#[test]
fn the_pencil_keeps_the_stroke_as_its_mode_says() {
    let mut smooth = workspace();
    smooth.paint.pencil_mode = PencilMode::Smooth;
    let (_, cubics) = counts(&arc(&mut smooth));
    assert!(cubics > 0, "curves");
    let mut straight = workspace();
    straight.paint.pencil_mode = PencilMode::Straighten;
    let (few, cubics) = counts(&arc(&mut straight));
    assert_eq!(cubics, 0, "straight pieces");
    let mut ink = workspace();
    ink.paint.pencil_mode = PencilMode::Ink;
    let (many, cubics) = counts(&arc(&mut ink));
    assert_eq!(cubics, 0);
    assert!(
        many > few,
        "ink keeps more of the drag: {many} against {few}"
    );
}

#[test]
fn the_mode_is_kept_with_the_preferences_and_an_unknown_one_reads_as_smooth() {
    let mut ws = workspace();
    ws.paint.pencil_mode = PencilMode::Ink;
    let saved = ws.preferences_json().expect("json");
    let mut fresh = workspace();
    fresh.restore_preferences(&saved).expect("restored");
    assert_eq!(fresh.paint.pencil_mode, PencilMode::Ink);
    fresh
        .restore_preferences(r#"{"pencil_mode":"wavy"}"#)
        .expect("a bad name");
    assert_eq!(fresh.paint.pencil_mode, PencilMode::Smooth);
}

#[test]
fn every_drawing_tool_honours_object_drawing() {
    for tool in [Tool::Rectangle, Tool::Ellipse, Tool::Line, Tool::PolyStar] {
        for object in [true, false] {
            let mut ws = workspace();
            ws.paint.object_drawing = object;
            ws.set_tool(tool);
            ws.commit_shape(tool, Pos2::new(20.0, 20.0), Pos2::new(120.0, 90.0));
            let shapes = drawings(&ws);
            assert!(!shapes.is_empty(), "{tool:?} drew");
            assert!(
                shapes
                    .iter()
                    .all(|d| matches!(d, Content::Shape(s) if s.is_merged() == !object)),
                "{tool:?} with Object Drawing {object}"
            );
        }
    }
    // The freehand tools and the vertex tools reach the layer the same way.
    for tool in [Tool::Pencil, Tool::Brush, Tool::Pen, Tool::Polygon] {
        assert!(tool.has_drawing_mode(), "{tool:?} shows the switch");
    }
    for object in [true, false] {
        let mut ws = workspace();
        ws.paint.object_drawing = object;
        let line = arc(&mut ws);
        assert_eq!(line.is_merged(), !object, "the Pencil");
    }
}

#[test]
fn insert_stick_figure_adds_six_named_layers_in_one_undo_step() {
    let mut ws = workspace();
    let before = layer_count(&ws);
    assert!(ws.is_enabled(MenuAction::InsertStickFigure));
    ws.perform(MenuAction::InsertStickFigure);
    assert_eq!(layer_count(&ws), before + 6);
    let layers = ws.document().scenes()[0].timeline().layers().to_vec();
    assert_eq!(layers[0].name(), "Head");
    assert_eq!(layers[5].name(), "Right leg");
    ws.undo();
    assert_eq!(layer_count(&ws), before, "one undo step");
}

#[test]
fn a_stick_figure_follows_object_drawing_and_the_stroke_in_hand() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.stroke_width = 9.0;
    ws.perform(MenuAction::InsertStickFigure);
    let layers = ws.document().scenes()[0].timeline().layers().to_vec();
    let flare_document::Content::Shape(body) = layers[1].spans()[0].content() else {
        panic!("a shape");
    };
    assert!(body.is_merged());
    assert_eq!(body.stroke().map(|s| s.width()), Some(9.0));
}

#[test]
fn insert_rigged_stick_figure_makes_a_rig_the_rigs_panel_shows_in_one_undo_step() {
    let mut ws = workspace();
    let before = layer_count(&ws);
    assert!(ws.is_enabled(MenuAction::InsertRiggedStickFigure));
    ws.perform(MenuAction::InsertRiggedStickFigure);
    assert_eq!(layer_count(&ws), before + 1);
    let symbol = ws.rig_symbol().expect("the panel has the figure's symbol");
    let rig = flare_editor::rig_library::find(ws.document(), symbol)
        .expect("reads")
        .expect("a rig");
    assert_eq!(rig.bones.len(), 10);
    ws.rig_set_pose(symbol, 2, 3, 0.4);
    let keyed = flare_editor::rig_library::find(ws.document(), symbol)
        .expect("reads")
        .expect("a rig");
    assert_eq!(keyed.keys.len(), 1, "the panel can key it");
    ws.undo();
    ws.undo();
    assert_eq!(layer_count(&ws), before, "the figure is one undo step");
    assert!(ws.document().rig_assets().is_empty());
}
