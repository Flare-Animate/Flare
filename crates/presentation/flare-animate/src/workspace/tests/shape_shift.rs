//! Shift holds the Rectangle and Oval tools to equal sides: a square, a circle.

use super::*;

/// The bounds of the shape a drag of `tool` from `from` to `to` committed, with Shift as `shift`.
/// The stroke is off, so the bounds are the box dragged out.
fn dragged(tool: Tool, shift: bool, from: Pos2, to: Pos2) -> Rect {
    let mut ws = workspace();
    ws.paint.stroke_enabled = false;
    ws.set_tool(tool);
    ws.begin_drag(from);
    ws.uniform_scale = shift;
    ws.update_drag(to);
    ws.end_drag();
    ops::shape_bounds(&drawn_shape(&ws, 1)).expect("bounds")
}

fn assert_close(a: Rect, b: Rect) {
    assert!(
        (a.min - b.min).length() < 1e-3 && (a.max - b.max).length() < 1e-3,
        "{a:?} != {b:?}"
    );
}

#[test]
fn shift_makes_the_rectangle_a_square() {
    let b = dragged(
        Tool::Rectangle,
        true,
        Pos2::new(10.0, 10.0),
        Pos2::new(90.0, 22.0),
    );
    assert_close(
        b,
        Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(90.0, 90.0)),
    );
}

#[test]
fn shift_makes_the_oval_a_circle_the_way_the_drag_went() {
    let b = dragged(
        Tool::Ellipse,
        true,
        Pos2::new(100.0, 100.0),
        Pos2::new(70.0, 40.0),
    );
    assert_close(
        b,
        Rect::from_min_max(Pos2::new(40.0, 40.0), Pos2::new(100.0, 100.0)),
    );
}

#[test]
fn without_shift_the_rectangle_and_oval_end_at_the_pointer() {
    for tool in [Tool::Rectangle, Tool::Ellipse] {
        let b = dragged(tool, false, Pos2::new(10.0, 10.0), Pos2::new(90.0, 22.0));
        assert_close(
            b,
            Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(90.0, 22.0)),
        );
    }
}

/// Drags `tool` across the stage through the window's own events, wider than tall, with
/// `modifiers` held. Returns the committed shape's bounds and the preview's box on screen just
/// before the pointer is let go.
fn dragged_on_the_stage(tool: Tool, modifiers: Modifiers) -> (Rect, Rect) {
    let mut ws = workspace();
    ws.paint.stroke_enabled = false;
    ws.set_tool(tool);
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    pass(
        &mut ws,
        &ctx,
        input(0.15, vec![Event::ModifiersChanged(modifiers)]),
    );
    let button = |at, pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    let start = Pos2::new(500.0, 330.0);
    pass(&mut ws, &ctx, input(0.2, vec![Event::PointerMoved(start)]));
    pass(&mut ws, &ctx, input(0.3, vec![button(start, true)]));
    let mut time = 0.3;
    let mut at = start;
    for step in 1..=6 {
        time += 0.02;
        at = Pos2::new(500.0 + 20.0 * step as f32, 330.0 + 5.0 * step as f32);
        pass(&mut ws, &ctx, input(time, vec![Event::PointerMoved(at)]));
    }
    ws.paint.fill = Color32::from_rgb(200, 30, 30);
    let band_fill = ws.paint.fill.gamma_multiply(0.5);
    let mut dragging = ctx.run_ui(input(time + 0.01, vec![]), |ui| ws.show(ui));
    dragging.textures_delta.clear();
    let band = dragging
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::epaint::Shape::Rect(r) if r.fill == band_fill => Some(r.rect),
            egui::epaint::Shape::Ellipse(e) if e.fill == band_fill => {
                Some(Rect::from_center_size(e.center, e.radius * 2.0))
            }
            _ => None,
        })
        .expect("the preview is drawn while dragging");
    pass(&mut ws, &ctx, input(time + 0.02, vec![button(at, false)]));
    assert_eq!(drawing_count(&ws), 1, "the shape was committed");
    let bounds = ops::shape_bounds(&drawn_shape(&ws, 1)).expect("bounds");
    (bounds, band)
}

#[test]
fn the_stage_reads_shift_and_the_preview_shows_the_square_and_circle() {
    for tool in [Tool::Rectangle, Tool::Ellipse] {
        let (free, band) = dragged_on_the_stage(tool, Modifiers::NONE);
        assert!(
            free.width() > free.height() + 10.0,
            "{tool:?} free: {free:?}"
        );
        assert!(
            band.width() > band.height() + 10.0,
            "{tool:?} free preview: {band:?}"
        );
        let (held, band) = dragged_on_the_stage(tool, Modifiers::SHIFT);
        assert!(
            (held.width() - held.height()).abs() < 1e-3,
            "{tool:?}: {held:?}"
        );
        assert!(
            (band.width() - band.height()).abs() < 1e-3,
            "{tool:?} preview: {band:?}"
        );
    }
}
