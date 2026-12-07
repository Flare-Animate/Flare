//! The timeline has no end: scrolling right keeps showing empty frames, so a person can scroll
//! far past the scene, click a frame out there and press F5 to make the animation that long.

use super::layer_names::{click, settle};
use super::*;
use egui::PointerButton;

/// The first frame shown left of the name column's edge, where the timeline was last drawn.
fn first_frame_in_view(ws: &Workspace) -> f32 {
    let l = ws.timeline_layout.expect("the timeline was drawn");
    l.frame_at(l.label_edge)
}

fn scroll_right(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, over: Pos2) {
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(-5000.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    *time += 0.05;
    pass(
        ws,
        ctx,
        input(*time, vec![Event::PointerMoved(over), wheel]),
    );
    for _ in 0..3 {
        *time += 0.05;
        run(ws, ctx, *time);
    }
}

#[test]
fn scrolling_right_keeps_finding_frames_to_click_and_f5_makes_the_scene_that_long() {
    let (ctx, mut ws) = (egui::Context::default(), blank_workspace());
    flare_ui::icons::install(&ctx);
    rect(&mut ws);
    let mut time = 0.0;
    settle(&mut ws, &ctx, &mut time);
    let l = ws.timeline_layout.expect("the timeline was drawn");
    let over = Pos2::new(l.label_edge + 40.0, l.row_top(0) + 10.0);
    // A panel's worth of frames at most was ever reachable before; scroll well past that.
    let mut last = first_frame_in_view(&ws);
    for step in 0..40 {
        scroll_right(&mut ws, &ctx, &mut time, over);
        let now = first_frame_in_view(&ws);
        assert!(now > last, "step {step}: stuck at frame {now}");
        last = now;
    }
    assert!(last > 2000.0, "scrolled only to frame {last}");

    // Click a cell out there, then F5: the drawing is held out to it. The scroll eases to a
    // stop first, as it does before a person clicks.
    for _ in 0..10 {
        settle(&mut ws, &ctx, &mut time);
    }
    let l = ws.timeline_layout.expect("still drawn");
    let target = l.frame_at(l.label_edge).ceil() as u32 + 5;
    let at = Pos2::new(l.frame_x(target as f32 + 0.5), l.row_top(0) + 10.0);
    click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    assert_eq!(ws.frame(), target, "the playhead is on the clicked cell");
    time += 0.1;
    pass(
        &mut ws,
        &ctx,
        input(time, vec![key(Key::F5, Modifiers::NONE)]),
    );
    assert_eq!(ws.status(), None);
    assert_eq!(ws.scene_frames(), target + 1, "the scene runs to the cell");
    assert_eq!(active_spans(&ws), vec![(0, target + 1)]);
}

#[test]
fn an_hour_long_scene_can_be_made_and_still_has_frames_past_its_end() {
    let mut ws = blank_workspace();
    rect(&mut ws);
    let hour = 24 * 60 * 60; // at the 24 fps a new document has
    // Scrolled to the panel before the last frame of an hour, the cells reach it and beyond.
    let shown = ws.timeline_shown(800.0, (hour - 80) as f32 * 10.0, 10.0);
    assert!(shown > hour, "{shown} cells");
    ws.set_frame_in_view(hour - 1, shown);
    ws.frame_edit(FrameOp::InsertFrame);
    assert_eq!(ws.status(), None);
    assert_eq!(ws.scene_frames(), hour, "an hour of frames");
    assert!(
        ws.timeline_shown(800.0, 0.0, 10.0) >= hour + 80,
        "and a panel of empty frames after the hour"
    );
}
