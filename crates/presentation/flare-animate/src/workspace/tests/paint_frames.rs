//! The Paint Bucket and Ink Bottle over frames edited together: one click paints the same place
//! in every keyframe of the selected frames, as one undo step, and leaves other layers, frames
//! outside the selection and keyframes where the click lands on nothing alone.

use super::*;
use flare_core::LayerId;
use flare_document::Stroke as ShapeStroke;

const RED: Color32 = Color32::from_rgb(200, 30, 30);

/// A workspace whose stage shows at 100%, so a screen point is a stage unit.
fn at_full_size() -> Workspace {
    let mut ws = workspace();
    ws.set_stage_size(550, 400);
    ws.stage_panel = Rect::from_min_size(Pos2::ZERO, Vec2::new(550.0, 400.0));
    ws
}

fn line(from: (f64, f64), to: (f64, f64)) -> Shape {
    let stroke = ShapeStroke::new(3.0, Rgba8::opaque(0, 0, 0)).expect("stroke");
    Shape::line(ShapeId::new(), from, to, stroke).expect("line")
}

/// Four separate lines closing a square from `at` to `at + 100`.
fn lines_around(ws: &mut Workspace, at: f64) {
    let (a, b) = (at, at + 100.0);
    for (from, to) in [
        ((a, a), (b, a)),
        ((b, a), (b, b)),
        ((b, b), (a, b)),
        ((a, b), (a, a)),
    ] {
        ws.draw_shape(line(from, to), "line");
    }
}

/// The fills of the shapes in the layer's keyframe starting at `start`, bottom first.
fn fills(ws: &Workspace, layer: LayerId, start: u32) -> Vec<Rgba8> {
    ws.layer(layer)
        .and_then(|l| l.spans().iter().find(|s| s.start() == start))
        .map(|s| {
            s.elements()
                .filter_map(|c| match c {
                    Content::Shape(shape) => Some(shape.fill()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Rectangles at frames 0, 8 and 16 of a layer, each covering (60, 35) but the last, and a
/// rectangle on a second layer over the same place at frame 8. Returns both layers.
fn rectangles() -> (Workspace, LayerId, LayerId) {
    let mut ws = at_full_size();
    ws.commit_rectangle(Pos2::new(10.0, 10.0), Pos2::new(110.0, 60.0));
    for (frame, x) in [(8, 40.0), (16, 300.0)] {
        ws.set_frame(frame);
        ws.perform(MenuAction::InsertBlankKeyframe);
        ws.commit_rectangle(Pos2::new(x, 10.0), Pos2::new(x + 100.0, 60.0));
    }
    let walk = ws.active_layer_id().expect("layer");
    ws.perform(MenuAction::NewLayer);
    let other = ws.active_layer_id().expect("other layer");
    ws.set_frame(8);
    ws.commit_rectangle(Pos2::new(0.0, 0.0), Pos2::new(200.0, 100.0));
    ws.set_frame(0);
    (ws, walk, other)
}

#[test]
fn the_bucket_fills_the_shape_under_the_click_in_every_selected_keyframe_as_one_step() {
    let (mut ws, walk, other) = rectangles();
    let other_before = ws.layer(other).cloned();
    let far_before = fills(&ws, walk, 16);
    ws.select_frames(walk, 0, 20);
    ws.set_tool(Tool::Bucket);
    ws.paint.fill = RED;
    let steps = ws.active().undo_labels().count();
    ws.click_with_tool(Pos2::new(60.0, 35.0), false);
    let red = Rgba8::opaque(200, 30, 30);
    assert_eq!(fills(&ws, walk, 0), vec![red]);
    assert_eq!(fills(&ws, walk, 8), vec![red], "the next keyframe too");
    assert_eq!(fills(&ws, walk, 16), far_before, "the click misses it");
    assert_eq!(
        ws.layer(other).cloned(),
        other_before,
        "another layer stays"
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    ws.undo();
    assert_ne!(fills(&ws, walk, 8), vec![red], "undone together");
    assert_ne!(fills(&ws, walk, 0), vec![red]);
}

#[test]
fn only_the_selected_frames_are_painted() {
    let (mut ws, walk, _) = rectangles();
    let later = fills(&ws, walk, 8);
    ws.select_frames(walk, 0, 4);
    ws.set_tool(Tool::Bucket);
    ws.paint.fill = RED;
    ws.click_with_tool(Pos2::new(60.0, 35.0), false);
    assert_eq!(fills(&ws, walk, 0), vec![Rgba8::opaque(200, 30, 30)]);
    assert_eq!(fills(&ws, walk, 8), later, "outside the selection");
}

#[test]
fn the_bucket_fills_the_area_lines_close_in_every_selected_keyframe() {
    let mut ws = at_full_size();
    lines_around(&mut ws, 100.0);
    ws.set_frame(8);
    ws.perform(MenuAction::InsertBlankKeyframe);
    lines_around(&mut ws, 110.0);
    ws.set_frame(16);
    ws.perform(MenuAction::InsertBlankKeyframe);
    lines_around(&mut ws, 300.0);
    ws.set_frame(0);
    let walk = ws.active_layer_id().expect("layer");
    let keyframes = |ws: &Workspace| ws.layer(walk).map_or(0, |l| l.spans().len());
    let before = keyframes(&ws);
    ws.select_frames(walk, 0, 20);
    ws.set_tool(Tool::Bucket);
    ws.paint.fill = RED;
    ws.click_with_tool(Pos2::new(150.0, 150.0), false);
    let red = Rgba8::opaque(200, 30, 30);
    for start in [0, 8] {
        let all = fills(&ws, walk, start);
        assert_eq!(all.len(), 5, "a fill and four lines at {start}");
        assert_eq!(all[0], red, "the fill goes under the lines at {start}");
    }
    assert_eq!(fills(&ws, walk, 16).len(), 4, "open where the click is");
    assert_eq!(keyframes(&ws), before, "no keyframe is made");
}

#[test]
fn the_ink_bottle_outlines_the_shape_in_every_selected_keyframe() {
    let (mut ws, walk, _) = rectangles();
    ws.select_frames(walk, 0, 20);
    ws.set_tool(Tool::InkBottle);
    ws.paint.stroke_color = Color32::from_rgb(1, 2, 3);
    ws.paint.stroke_width = 5.0;
    ws.click_with_tool(Pos2::new(60.0, 35.0), false);
    for start in [0, 8] {
        let layer = ws.layer(walk).expect("layer");
        let span = layer.spans().iter().find(|s| s.start() == start);
        let stroke = span
            .and_then(|s| match s.element(0) {
                Some(Content::Shape(shape)) => shape.stroke(),
                _ => None,
            })
            .expect("outlined");
        assert_eq!(stroke.color(), Rgba8::opaque(1, 2, 3), "at {start}");
    }
}
