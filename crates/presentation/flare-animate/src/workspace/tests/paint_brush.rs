//! The Paint Brush in the workspace: a drag lays a width-profiled line in the stroke colour that
//! the Width tool can reshape, one undo step, and its settings are kept with the preferences.

use super::*;
use flare_input::{InputSample, PointerKind};
use flare_tools::brush::Taper;
use flare_tools::paint_brush::PaintBrushOptions;

fn pen(x: f64, y: f64, pressure: f32) -> InputSample {
    InputSample::new(x, y, pressure, PointerKind::Pen).expect("sample")
}

/// Drags the Paint Brush along `points` with the pen's pressure at each, as the stage does.
fn drag(ws: &mut Workspace, points: impl IntoIterator<Item = (f64, f64, f32)>) {
    for (x, y, p) in points {
        let sample = pen(x, y, p);
        if let Some(steady) = ws.steady_freehand(sample, 1.0) {
            ws.push_freehand(steady, 1.0);
        }
    }
}

#[test]
fn a_drag_lays_a_width_profiled_line_in_the_stroke_color_and_undoes_in_one_step() {
    let mut ws = workspace();
    ws.set_tool(Tool::PaintBrush);
    ws.paint_brush = PaintBrushOptions {
        size: 16.0,
        light: 0.15,
        taper: Taper::NONE,
    };
    let before = drawing_count(&ws);
    drag(
        &mut ws,
        (0..=20).map(|i| {
            let t = f64::from(i);
            (20.0 + t * 8.0, 60.0, if i < 10 { 1.0 } else { 0.15 })
        }),
    );
    ws.finish_freehand(1.0);
    assert!(ws.freehand.is_empty());
    assert_eq!(drawing_count(&ws), before + 1);
    let shape = drawn_shape(&ws, before + 1);
    let stroke = shape.stroke().expect("a stroke");
    assert!((stroke.width() - 16.0).abs() < 1e-9);
    assert_eq!(shape.fill().a, 0, "no fill: the line is its stroke");
    let profile = shape.width().expect("the pressure makes a profile");
    assert!(profile.at(0.1).0 > profile.at(0.9).0 + 0.4);
    ws.undo();
    assert_eq!(drawing_count(&ws), before);
}

#[test]
fn a_click_without_movement_draws_nothing() {
    let mut ws = workspace();
    ws.set_tool(Tool::PaintBrush);
    let before = drawing_count(&ws);
    ws.freehand = vec![pen(5.0, 5.0, 1.0)];
    ws.finish_freehand(1.0);
    assert_eq!(drawing_count(&ws), before);
}

#[test]
fn the_settings_are_kept_with_the_preferences_and_stay_in_range() {
    let mut ws = workspace();
    ws.paint_brush = PaintBrushOptions {
        size: 33.0,
        light: 0.4,
        taper: Taper::new(12.0, 30.0),
    };
    let saved = ws.preferences_json().expect("json");
    let mut fresh = workspace();
    fresh.restore_preferences(&saved).expect("restored");
    assert_eq!(fresh.paint_brush.size, 33.0);
    assert!((fresh.paint_brush.light - 0.4).abs() < 1e-6);
    assert_eq!(fresh.paint_brush.taper, Taper::new(12.0, 30.0));
    let wild = saved.replace("\"paint_brush_size\": 33.0", "\"paint_brush_size\": 5000.0");
    let mut odd = workspace();
    odd.restore_preferences(&wild).expect("restored");
    assert_eq!(odd.paint_brush.size, 200.0);
}
