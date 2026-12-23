//! Holding the Space bar lends the stage the Hand, as in Animate: a drag pans whatever tool is
//! picked, and the tool comes back once the bar is let go. After a click in the timeline the bar
//! plays and pauses instead.

use super::*;

fn space(pressed: bool) -> Event {
    Event::Key {
        key: Key::Space,
        physical_key: Some(Key::Space),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn button(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn origin_on_screen(ws: &Workspace) -> Pos2 {
    ws.stage_view
        .to_screen(ws.stage_panel, ws.stage_extent(), Pos2::ZERO)
}

fn laid_out() -> (Workspace, egui::Context, f64) {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    for time in [0.0, 0.01, 0.02] {
        run(&mut ws, &ctx, time);
    }
    (ws, ctx, 0.02)
}

/// Each event in a pass of its own, then one pass with nothing happening.
fn play(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, events: Vec<Event>) {
    for event in events {
        *time += 0.02;
        pass(ws, ctx, input(*time, vec![event]));
    }
    *time += 0.02;
    pass(ws, ctx, input(*time, vec![]));
}

fn drag(ws: &Workspace, by: Vec2) -> Vec<Event> {
    let from = ws.stage_panel.center() + Vec2::new(-100.0, 50.0);
    let mut events = vec![Event::PointerMoved(from), button(from, true)];
    for step in 1..=10 {
        events.push(Event::PointerMoved(from + by * (step as f32 / 10.0)));
    }
    events.push(button(from + by, false));
    events
}

#[test]
fn a_drag_with_space_held_pans_and_draws_nothing() {
    let (mut ws, ctx, mut time) = laid_out();
    ws.set_tool(Tool::Brush);
    let (before, count) = (origin_on_screen(&ws), drawing_count(&ws));
    let mut events = vec![space(true)];
    events.extend(drag(&ws, Vec2::new(80.0, 30.0)));
    play(&mut ws, &ctx, &mut time, events);
    assert!(ws.space_hand(), "the bar is still down");
    let moved = origin_on_screen(&ws) - before;
    assert!(moved.length() > 50.0, "the view panned: {moved:?}");
    assert_eq!(drawing_count(&ws), count, "the brush drew nothing");
    assert_eq!(ws.tool(), Tool::Brush, "the brush is still the tool picked");
    play(&mut ws, &ctx, &mut time, vec![space(false)]);
    assert!(!ws.space_hand(), "letting go gives the tool back");
    assert!(!ws.is_playing(), "on the stage the bar does not play");
}

#[test]
fn a_drag_after_space_is_let_go_uses_the_tool_again() {
    let (mut ws, ctx, mut time) = laid_out();
    ws.set_tool(Tool::Rectangle);
    play(&mut ws, &ctx, &mut time, vec![space(true), space(false)]);
    let before = origin_on_screen(&ws);
    let count = drawing_count(&ws);
    let events = drag(&ws, Vec2::new(80.0, 60.0));
    play(&mut ws, &ctx, &mut time, events);
    assert_eq!(origin_on_screen(&ws), before, "no pan");
    assert!(drawing_count(&ws) > count, "the rectangle was drawn");
}

#[test]
fn after_a_click_in_the_timeline_space_plays() {
    let (mut ws, ctx, mut time) = laid_out();
    ws.frame_focus.on_frames = true;
    play(&mut ws, &ctx, &mut time, vec![space(true)]);
    assert!(ws.is_playing());
    assert!(!ws.space_hand(), "no Hand while the timeline has the keys");
}
