//! Marking keyframes with a color, from the code and through the menu on a right click.

use super::layer_names::{find, press};
use super::*;
use egui::PointerButton;
use flare_core::Rgba8;
use flare_document::KEYFRAME_MARKS;

const RED: Rgba8 = KEYFRAME_MARKS[0].1;
const GREEN: Rgba8 = KEYFRAME_MARKS[3].1;

fn marks(ws: &Workspace, layer: LayerId) -> Vec<Option<Rgba8>> {
    ws.layer(layer)
        .expect("layer")
        .spans()
        .iter()
        .map(flare_document::FrameSpan::mark)
        .collect()
}

#[test]
fn the_keyframe_at_the_playhead_or_every_selected_one_is_marked_in_one_undo_step() {
    // Two keyframes: 0..12 and 12..24.
    let (mut ws, layer) = two_exposures();
    ws.select_layer(layer);
    ws.set_frame(14);
    ws.mark_keyframes(Some(RED));
    assert_eq!(marks(&ws, layer), vec![None, Some(RED)]);
    ws.select_frames(layer, 3, 13);
    ws.mark_keyframes(Some(GREEN));
    assert_eq!(marks(&ws, layer), vec![Some(GREEN); 2]);
    ws.undo();
    assert_eq!(marks(&ws, layer), vec![None, Some(RED)], "one step");
    ws.frame_range = None;
    ws.set_frame(12);
    ws.mark_keyframes(None);
    assert_eq!(marks(&ws, layer), vec![None, None], "No Mark takes it off");
}

#[test]
fn frames_with_no_keyframe_say_so_and_change_nothing_and_a_locked_layer_is_marked() {
    let (mut ws, layer) = two_exposures();
    ws.select_layer(layer);
    ws.toggle_layer_locked(layer);
    ws.mark_keyframes(Some(RED));
    assert!(ws.status().is_none(), "a lock is for the stage");
    ws.toggle_layer_locked(layer);
    ws.select_frames(layer, 40, 45);
    ws.mark_keyframes(Some(RED));
    assert!(ws.status().is_some_and(|m| m.contains("no keyframe")));
    assert_eq!(
        marks(&ws, layer),
        vec![Some(RED), None],
        "the mark made while locked, nothing more"
    );
}

/// Moves to `at` and clicks it with `button`, a frame apart.
fn click(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, at: Pos2, button: PointerButton) {
    for events in [
        vec![Event::PointerMoved(at)],
        vec![press(at, button, true)],
        vec![press(at, button, false)],
        vec![],
    ] {
        *time += 0.05;
        pass(ws, ctx, input(*time, events));
    }
}

/// Draws a few passes until `wanted` is on screen, and says where.
fn wait_for(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, wanted: &str) -> Pos2 {
    let mut at = None;
    for _ in 0..4 {
        *time += 0.1;
        at = find(ws, ctx, *time, vec![], wanted).or(at);
    }
    at.unwrap_or_else(|| panic!("{wanted:?} is drawn"))
}

#[test]
fn a_color_chosen_from_the_frame_menu_marks_the_keyframe_clicked() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    flare_ui::icons::install(&ctx);
    rect(&mut ws);
    let layer = ws.current_layer.expect("layer");
    let mut time = 0.0;
    let name = wait_for(&mut ws, &ctx, &mut time, "Layer 1");
    let l = ws.timeline_layout.expect("drawn");
    // The rectangle's keyframe starts at frame 0.
    click(
        &mut ws,
        &ctx,
        &mut time,
        egui::pos2(l.frame_x(0.5), name.y),
        PointerButton::Secondary,
    );
    let submenu = wait_for(&mut ws, &ctx, &mut time, "Mark Keyframe");
    for _ in 0..3 {
        time += 0.1;
        pass(
            &mut ws,
            &ctx,
            input(time, vec![Event::PointerMoved(submenu)]),
        );
    }
    let red = wait_for(&mut ws, &ctx, &mut time, "\u{25cf}Red");
    click(&mut ws, &ctx, &mut time, red, PointerButton::Primary);
    assert_eq!(marks(&ws, layer)[0], Some(RED), "{:?}", ws.status());
}
