//! A ball dropped with a motion tween, as Animate does it: draw it, Create Motion Tween, go to
//! the frame it lands on and drag it down. Before, a drawing could not be motion tweened, and a
//! drag part of the way along moved the whole tween.

use super::*;
use flare_document::Tween;

/// (start, length, tween) of the first layer's spans.
fn spans(ws: &Workspace) -> Vec<(u32, u32, Tween)> {
    ws.document().scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get(), s.tween()))
        .collect()
}

/// The middle of the one instance on the stage at `frame`.
fn ball_at(ws: &Workspace, frame: u32) -> Pos2 {
    let scene = ws.scene_id().expect("scene");
    let placed = flare_eval::evaluate(ws.document(), scene, frame).expect("eval");
    assert_eq!(placed.len(), 1, "one instance at frame {frame}");
    let at = placed[0].transform.translation;
    Pos2::new(at.x as f32, at.y as f32)
}

/// The rectangle from (10, 10) to (110, 60), selected and motion tweened, and the first layer's
/// spans before the tween.
fn tweened_drawing() -> (Workspace, Vec<(u32, u32, Tween)>) {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    let before = spans(&ws);
    assert!(ws.is_enabled(MenuAction::ToggleMotionTween));
    ws.perform(MenuAction::ToggleMotionTween);
    (ws, before)
}

#[test]
fn create_motion_tween_makes_the_drawing_a_symbol_in_place() {
    let (mut ws, before) = tweened_drawing();
    assert!(
        ws.status().is_some_and(|s| s.contains("Symbol 1")),
        "{:?}",
        ws.status()
    );
    assert!(ws.selection_holds_instance());
    assert_eq!(ws.selection_tween(), Some(Tween::Linear));
    assert_eq!(
        ws.label(MenuAction::ToggleMotionTween),
        "Remove Classic Tween"
    );
    let length = before[0].1;
    assert_eq!(spans(&ws), vec![(0, length, Tween::Linear)]);
    assert_eq!(ball_at(&ws, 0), Pos2::new(60.0, 35.0), "it has not moved");
    ws.undo();
    assert_eq!(spans(&ws), before, "one undo step");
    assert!(ws.document().symbols().is_empty());
}

#[test]
fn dragging_it_at_the_frame_it_lands_on_makes_a_keyframe_there() {
    let (mut ws, _) = tweened_drawing();
    let last = spans(&ws)[0].1 - 1;
    ws.set_frame(last);
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(60.0, 35.0), false);
    ws.begin_drag(Pos2::new(60.0, 35.0));
    ws.update_drag(Pos2::new(60.0, 235.0));
    ws.end_drag();
    assert_eq!(
        spans(&ws),
        vec![(0, last, Tween::Linear), (last, 1, Tween::Linear)]
    );
    assert_eq!(ws.selected.map(|s| s.start), Some(last), "the new keyframe");
    assert_eq!(
        ball_at(&ws, 0),
        Pos2::new(60.0, 35.0),
        "it still starts up there"
    );
    assert_eq!(ball_at(&ws, last), Pos2::new(60.0, 235.0));
    let falling = ball_at(&ws, last / 2);
    assert!(
        falling.y > 35.0 && falling.y < 235.0,
        "on its way down: {falling:?}"
    );
}

#[test]
fn a_scale_part_of_the_way_pops_it_out_there_and_not_before() {
    let (mut ws, _) = tweened_drawing();
    ws.set_frame(6);
    ws.set_tool(Tool::FreeTransform);
    ws.select_at(Pos2::new(60.0, 35.0), false);
    let before = shape_bounds(&ws);
    // The bottom-right handle, dragged out to twice the size.
    ws.begin_drag(before.max);
    ws.update_drag(before.min + (before.max - before.min) * 2.0);
    ws.end_drag();
    assert_eq!(spans(&ws)[0], (0, 6, Tween::Linear));
    assert_eq!(spans(&ws)[1].0, 6);
    let scene = ws.scene_id().expect("scene");
    let size = |frame| {
        flare_eval::evaluate(ws.document(), scene, frame).expect("eval")[0]
            .transform
            .matrix2
            .x_axis
            .x
    };
    assert!((size(0) - 1.0).abs() < 1e-6, "frame 0 keeps its size");
    assert!((size(6) - 2.0).abs() < 1e-3, "{}", size(6));
    assert!(size(3) > 1.0 && size(3) < 2.0, "growing on the way");
}

#[test]
fn with_nothing_selected_it_tweens_what_the_active_layer_shows() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.selected = None;
    ws.also_selected.clear();
    assert!(ws.is_enabled(MenuAction::ToggleMotionTween));
    ws.perform(MenuAction::ToggleMotionTween);
    assert_eq!(spans(&ws)[0].2, Tween::Linear);
    assert!(ws.selection_holds_instance(), "and selects it");
}

#[test]
fn two_drawings_in_one_keyframe_say_why_they_cannot_tween() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 60.0));
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(60.0, 35.0), false);
    assert!(!ws.is_enabled(MenuAction::ToggleMotionTween));
    ws.toggle_motion_tween();
    assert!(
        ws.status().is_some_and(|s| s.contains("moves one thing")),
        "{:?}",
        ws.status()
    );
    assert_eq!(spans(&ws)[0].2, Tween::None);
}
