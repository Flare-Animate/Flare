//! Tests of the controls in `fields.rs`.
#![allow(clippy::expect_used)]

use super::*;

#[test]
fn the_dial_counts_clockwise_from_the_right_as_the_stage_does() {
    let c = Pos2::new(10.0, 10.0);
    let at = |x, y, snap| angle_toward(c, Pos2::new(x, y), snap);
    assert_eq!(at(20.0, 10.0, false), Some(0.0));
    assert_eq!(
        at(10.0, 20.0, false),
        Some(90.0),
        "down the screen is a quarter clockwise"
    );
    assert_eq!(at(10.0, 0.0, false), Some(-90.0));
    let near = at(20.0, 12.0, true).expect("an angle");
    assert_eq!(near, 15.0, "11 degrees snaps to 15 with Shift");
    assert_eq!(at(10.2, 10.2, false), None, "the middle points nowhere");
}

#[test]
fn an_angle_is_brought_into_its_range_by_whole_turns() {
    assert_eq!(wrap_degrees(-90.0, &(0.0..=359.0)), 270.0);
    assert_eq!(wrap_degrees(270.0, &(-180.0..=180.0)), -90.0);
    assert_eq!(wrap_degrees(30.0, &(-45.0..=45.0)), 30.0);
    assert_eq!(
        wrap_degrees(90.0, &(-45.0..=45.0)),
        45.0,
        "a range short of a turn holds it at its end"
    );
}

#[test]
fn clicking_the_dial_points_it_there() {
    let ctx = egui::Context::default();
    let mut degrees = 0.0;
    let mut changed = false;
    let mut dial = egui::Rect::NOTHING;
    let frame = |step: usize, events: Vec<egui::Event>| egui::RawInput {
        time: Some(step as f64 * 0.1),
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(200.0, 100.0),
        )),
        events,
        ..egui::RawInput::default()
    };
    // First learn where the dial is drawn, then press and let go just below its middle.
    let mut out = ctx.run_ui(frame(0, vec![]), |ui| {
        dial = angle_dial(ui, &mut degrees, -180.0..=180.0).rect;
    });
    out.textures_delta.clear();
    let below = dial.center() + Vec2::new(0.0, 6.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: below,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for (step, events) in [
        vec![egui::Event::PointerMoved(below)],
        vec![button(true)],
        vec![button(false)],
    ]
    .into_iter()
    .enumerate()
    {
        let mut out = ctx.run_ui(frame(step + 1, events), |ui| {
            changed |= angle_dial(ui, &mut degrees, -180.0..=180.0).changed();
        });
        out.textures_delta.clear();
    }
    assert!(changed);
    assert!((degrees - 90.0).abs() < 1.0, "it points down: {degrees}");
}
