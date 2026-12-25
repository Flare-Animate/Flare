//! Steadying and guiding a freehand stroke in the workspace: the Pencil, Brush and Eraser share
//! the stabilizer's modes and the ruler, a catching-up line reaches a still pen as time passes,
//! a string stops the stroke where the line is, and the settings are kept with the preferences.

use super::*;
use flare_input::{InputSample, PointerKind, SteadyMode};
use flare_tools::guide::GuideKind;
use glamx::DVec2;

fn mouse(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 1.0, PointerKind::Mouse).expect("sample")
}

/// Drags the tool in hand along `points` the way the stage does.
fn drag(ws: &mut Workspace, points: impl IntoIterator<Item = (f64, f64)>) {
    for (x, y) in points {
        if let Some(sample) = ws.steady_freehand(mouse(x, y), 1.0) {
            ws.lay_freehand(sample, 1.0);
        }
    }
}

fn shake(i: i32) -> (f64, f64) {
    (
        f64::from(i) * 2.0,
        50.0 + if i % 2 == 0 { 4.0 } else { -4.0 },
    )
}

fn spread(ws: &Workspace) -> f64 {
    let ys: Vec<f64> = ws.freehand.iter().skip(10).map(|s| s.y).collect();
    ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min)
}

#[test]
fn the_pencil_and_the_eraser_are_steadied_by_the_shared_level_and_blur_is_not() {
    let mut pencil = workspace();
    pencil.set_tool(Tool::Pencil);
    pencil.paint.steady.level = 8;
    drag(&mut pencil, (0..60).map(shake));
    assert!(spread(&pencil) < 2.0, "{}", spread(&pencil));
    let mut eraser = workspace();
    eraser.set_tool(Tool::Eraser);
    eraser.paint.steady.level = 8;
    assert!(eraser.steadies());
    let mut blur = workspace();
    blur.set_tool(Tool::Blur);
    blur.paint.steady.level = 8;
    assert!(!blur.steadies());
    // Off leaves the hand as it is, whatever the level.
    let mut off = workspace();
    off.set_tool(Tool::Pencil);
    off.paint.steady.level = 8;
    off.paint.steady.mode = SteadyMode::Off;
    drag(&mut off, (0..60).map(shake));
    assert!(spread(&off) > 7.0);
}

#[test]
fn a_pulled_string_ignores_wobbles_and_ends_the_stroke_where_the_line_is() {
    let mut ws = workspace();
    ws.set_tool(Tool::Pencil);
    ws.paint.steady.mode = SteadyMode::String;
    ws.paint.steady.string_length = 20.0;
    drag(&mut ws, (0..60).map(shake));
    assert!(spread(&ws) < 2.0, "{}", spread(&ws));
    let last = ws.freehand.last().copied().expect("drawn");
    assert!(
        (last.x - 98.0).abs() < 1.0,
        "trails by the string: {}",
        last.x
    );
    let samples_before = ws.freehand.len();
    ws.catch_up_freehand(1.0);
    assert_eq!(ws.freehand.len(), samples_before, "no run to the pointer");
}

#[test]
fn catching_up_reaches_a_still_pen_as_time_passes_and_a_plain_average_waits() {
    for (mode, reaches) in [(SteadyMode::CatchUp, true), (SteadyMode::Average, false)] {
        let mut ws = workspace();
        ws.set_tool(Tool::Pencil);
        ws.paint.steady.mode = mode;
        ws.paint.steady.level = 12;
        drag(&mut ws, (0..=50).map(|i| (f64::from(i) * 4.0, 30.0)));
        // The pen stays where it is: the stage hands the same sample in every frame.
        drag(&mut ws, [(200.0, 30.0), (200.0, 30.0)]);
        let mut ticking = true;
        for _ in 0..60 {
            ticking = ws.tick_freehand(1.0 / 60.0, 1.0);
        }
        let last = ws.freehand.last().copied().expect("drawn").x;
        assert_eq!((last - 200.0).abs() < 1e-6, reaches, "{mode:?}: {last}");
        assert!(!ticking);
    }
}

#[test]
fn a_perspective_ruler_lays_the_pencil_on_the_line_to_its_vanishing_point() {
    let mut ws = workspace();
    ws.set_tool(Tool::Pencil);
    ws.paint.steady.mode = SteadyMode::Off;
    ws.set_guide_kind(GuideKind::Perspective);
    ws.paint.steady.guide.vanishing = 1;
    ws.paint.steady.guide.points[0] = DVec2::new(400.0, 100.0);
    drag(
        &mut ws,
        (0..40).map(|i| (100.0 + f64::from(i) * 5.0, 300.0 + f64::from(i % 3))),
    );
    let towards = DVec2::new(300.0, -200.0).normalize();
    for s in &ws.freehand {
        let off = DVec2::new(s.x - 100.0, s.y - 300.0);
        assert!(off.perp_dot(towards).abs() < 1e-6, "{s:?}");
    }
    ws.finish_freehand(1.0);
    assert!(ws.freehand.is_empty() && ws.steady_stroke.is_none());
}

#[test]
fn a_ruler_is_put_on_the_stage_the_first_time_and_placing_ends_without_points() {
    let mut ws = workspace();
    ws.set_guide_kind(GuideKind::Ellipse);
    let extent = ws.stage_extent();
    let center = ws.paint.steady.guide.points[0];
    assert_eq!(
        center,
        DVec2::new(f64::from(extent.x) / 2.0, f64::from(extent.y) / 2.0)
    );
    ws.paint.steady.placing = true;
    ws.paint.steady.guide.points[0] = DVec2::new(5.0, 5.0);
    // Choosing another ruler keeps the points where they were put.
    ws.set_guide_kind(GuideKind::Perspective);
    assert_eq!(ws.paint.steady.guide.points[0], DVec2::new(5.0, 5.0));
    assert!(ws.paint.steady.placing);
    ws.set_guide_kind(GuideKind::Parallel);
    assert!(!ws.paint.steady.placing, "parallel lines have no points");
}

#[test]
fn the_steadying_is_kept_with_the_preferences_and_odd_values_are_held_in_range() {
    let mut ws = workspace();
    ws.paint.steady.mode = SteadyMode::String;
    ws.paint.steady.level = 7;
    ws.paint.steady.string_length = 85.0;
    let saved = ws.preferences_json().expect("json");
    let mut fresh = workspace();
    fresh.restore_preferences(&saved).expect("restored");
    assert_eq!(fresh.paint.steady.mode, SteadyMode::String);
    assert_eq!(fresh.paint.steady.level, 7);
    assert_eq!(fresh.paint.steady.string_length, 85.0);
    let wild = saved
        .replace("\"steady_mode\": \"string\"", "\"steady_mode\": \"rope\"")
        .replace("\"steady_level\": 7", "\"steady_level\": 250")
        .replace("\"string_length\": 85.0", "\"string_length\": 99999.0");
    let mut odd = workspace();
    odd.restore_preferences(&wild).expect("restored");
    assert_eq!(odd.paint.steady.mode, SteadyMode::Average);
    assert_eq!(odd.paint.steady.level, flare_input::MAX_STABILIZER_LEVEL);
    assert_eq!(
        odd.paint.steady.string_length,
        flare_input::MAX_STRING_LENGTH as f32
    );
}
