//! The Brush's modes in the workspace: Inside keeps a stroke to the fill it starts in, Behind
//! keeps it off the drawing, and a stroke a mode leaves nothing of changes nothing.

use super::*;
use flare_document::Content;
use flare_input::{InputSample, PointerKind};
use flare_tools::brush::BrushMode;

fn mouse(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 1.0, PointerKind::Mouse).expect("sample")
}

/// Brushes a line from `from` to `to` at y = 100, as a drag on the stage does.
fn brush_across(ws: &mut Workspace, from: f64, to: f64) {
    let steps = 50;
    for i in 0..=steps {
        let x = from + (to - from) * f64::from(i) / f64::from(steps);
        if let Some(steady) = ws.steady_freehand(mouse(x, 100.0), 1.0) {
            ws.push_freehand(steady, 1.0);
        }
    }
    ws.finish_freehand(1.0);
}

/// The fills of the first layer's keyframe at frame 0, bottom first.
fn fills(ws: &Workspace) -> Vec<flare_document::Shape> {
    let layer = &ws.document().scenes()[0].timeline().layers()[0];
    let span = layer.span_at(0).expect("keyframe");
    (0..span.element_count())
        .filter_map(|i| match span.element(i) {
            Some(Content::Shape(s)) if !s.fill_is_invisible() => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// The box round the points of the fills painted in `color`.
fn reach(ws: &Workspace, color: Rgba8) -> Option<(f64, f64)> {
    let xs: Vec<f64> = fills(ws)
        .iter()
        .filter(|s| s.fill() == color)
        .flat_map(|s| s.path().to_vec())
        .filter_map(|segment| match segment {
            flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
                Some(p.as_vec().x)
            }
            _ => None,
        })
        .collect();
    let min = xs.iter().copied().reduce(f64::min)?;
    let max = xs.iter().copied().reduce(f64::max)?;
    Some((min, max))
}

fn square_and_brush(mode: BrushMode) -> Workspace {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.paint.fill = Color32::from_rgb(255, 220, 0);
    ws.draw_shape(
        flare_document::Shape::rect(
            flare_core::ShapeId::new(),
            50.0,
            50.0,
            100.0,
            100.0,
            Rgba8::opaque(255, 220, 0),
        )
        .expect("square"),
        "square",
    );
    ws.set_tool(Tool::Brush);
    ws.brush_size = 10.0;
    ws.paint.fill = Color32::from_rgb(0, 0, 255);
    ws.paint.brush_mode = mode;
    ws
}

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

#[test]
fn inside_keeps_the_stroke_to_the_square_it_starts_in() {
    let mut ws = square_and_brush(BrushMode::Inside);
    brush_across(&mut ws, 100.0, 300.0);
    let (left, right) = reach(&ws, BLUE).expect("painted");
    assert!(left >= 49.9 && right <= 150.1, "{left} {right}");
}

#[test]
fn behind_keeps_the_stroke_off_the_square() {
    let mut ws = square_and_brush(BrushMode::Behind);
    brush_across(&mut ws, 0.0, 300.0);
    let blue: Vec<_> = fills(&ws)
        .into_iter()
        .filter(|s| s.fill() == BLUE)
        .collect();
    assert!(!blue.is_empty());
    let (left, right) = reach(&ws, BLUE).expect("painted");
    assert!(left < 10.0 && right > 290.0, "{left} {right}");
    // Nothing of the blue lies inside the square: its middle stays yellow.
    let yellow = fills(&ws)
        .into_iter()
        .find(|s| s.fill() == Rgba8::opaque(255, 220, 0))
        .expect("yellow");
    assert_eq!(fills(&ws).last().map(|s| s.fill()), Some(yellow.fill()));
}

#[test]
fn a_stroke_behind_wholly_over_the_square_says_so_and_changes_nothing() {
    let mut ws = square_and_brush(BrushMode::Behind);
    let before = fills(&ws).len();
    brush_across(&mut ws, 80.0, 120.0);
    assert_eq!(fills(&ws).len(), before);
    assert!(ws.status.is_some(), "the mode says why nothing was painted");
}
