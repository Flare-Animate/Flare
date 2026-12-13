//! The stage's zoom: the percentage field changes it only when it is used, and a double-click
//! on the Hand tool's button shows the stage at its real size.

use super::*;
use crate::workspace::panels::tool_slots::SLOT_GROUPS;

fn laid_out() -> (Workspace, egui::Context) {
    let (mut ws, ctx) = (workspace(), egui::Context::default());
    flare_ui::icons::install(&ctx);
    for time in [0.0, 0.01, 0.02] {
        run(&mut ws, &ctx, time);
    }
    (ws, ctx)
}

fn percent(ws: &Workspace) -> f32 {
    ws.stage_view.scale(ws.stage_panel, ws.stage_extent()) * 100.0
}

#[test]
fn a_tiny_window_does_not_change_the_zoom_the_stage_comes_back_at() {
    let (mut ws, ctx) = laid_out();
    assert!(ws.stage_view.is_fit());
    // Minimized, the window, and the stage panel in it, shrink to almost nothing: the zoom shown
    // falls under the field's 5%.
    let tiny = |time| RawInput {
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(40.0, 30.0))),
        ..RawInput::default()
    };
    for time in [1.0, 1.1, 1.2] {
        pass(&mut ws, &ctx, tiny(time));
    }
    for time in [2.0, 2.1, 2.2] {
        run(&mut ws, &ctx, time);
    }
    assert!(
        ws.stage_view.is_fit(),
        "back fitted to the window, not zoomed to {}%",
        percent(&ws)
    );
}

#[test]
fn a_zoom_asked_for_in_a_panel_with_no_size_is_ignored() {
    let (mut ws, _) = laid_out();
    let before = percent(&ws);
    ws.stage_panel = Rect::from_min_size(Pos2::ZERO, Vec2::new(2.0, 1.0));
    ws.set_stage_percent(5.0);
    ws.perform(MenuAction::ZoomIn);
    ws.stage_panel = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
    let fit = percent(&ws);
    assert!(
        ws.stage_view.is_fit(),
        "nothing changed: {before}% then {fit}%"
    );
}

#[test]
fn a_double_click_on_the_hand_shows_the_stage_at_its_real_size() {
    let hand = SLOT_GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .copied()
        .find(|slot| slot.iter().any(|v| v.tool == Some(Tool::Hand)))
        .expect("the Hand has a cell");
    let (mut ws, ctx) = laid_out();
    ws.stage_view
        .zoom_center(1.7, ws.stage_panel, ws.stage_extent());
    ws.stage_view.pan_by(Vec2::new(40.0, -25.0));
    assert!((percent(&ws) - 100.0).abs() > 1.0);
    let panel = ws.stage_panel;
    let cell = Pos2::new(12.0, 12.0);
    let cell_pass = |ws: &mut Workspace, time: f64, events: Vec<Event>| {
        let raw = RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 300.0))),
            events,
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            ws.slot_cell(ui, hand);
        });
        out.textures_delta.clear();
    };
    let press = |pressed| Event::PointerButton {
        pos: cell,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    cell_pass(&mut ws, 3.0, vec![Event::PointerMoved(cell)]);
    // Only drawing the cell here: the stage keeps the panel it was laid out in.
    ws.stage_panel = panel;
    for (i, event) in [press(true), press(false), press(true), press(false)]
        .into_iter()
        .enumerate()
    {
        cell_pass(&mut ws, 3.1 + 0.05 * i as f64, vec![event]);
        ws.stage_panel = panel;
    }
    assert!((percent(&ws) - 100.0).abs() < 0.01, "at {}%", percent(&ws));
    let image = ws.stage_view.image_rect(panel, ws.stage_extent());
    assert!(
        (image.center() - panel.center()).length() < 0.5,
        "and centered"
    );
}
