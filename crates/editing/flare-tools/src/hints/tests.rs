#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::{Fixture, add as insert_span, fixture, rect_span};
use flare_commands::LayerChange;
use flare_document::Tween;

/// A shape tween from a 10-unit square at the origin (frames 0 to 3) to one at x = 50 (frame 4).
fn tweened() -> Fixture {
    let mut f = fixture();
    insert_span(
        &mut f,
        rect_span(0, 4, 0.0, 0.0, 10.0, 10.0).with_tween(Tween::Shape),
    );
    insert_span(&mut f, rect_span(4, 1, 50.0, 0.0, 10.0, 10.0));
    f
}

/// Applies the batch a tool made (the call is evaluated first, so the fixture is free to borrow).
macro_rules! run {
    ($f:ident, $call:expr) => {{
        let batch = $call.expect("the tools make a batch");
        $f.session
            .apply(batch)
            .expect("a batch the tools made applies");
    }};
}

fn view_at(f: &Fixture, frame: u32) -> HintsView {
    view(f.session.document(), f.scene, f.layer, frame).expect("a shape tween at this frame")
}

#[test]
fn a_frame_names_the_tween_the_stage_would() {
    let f = tweened();
    let doc = f.session.document();
    let side = |frame| tween_at(doc, f.scene, f.layer, frame).map(|t| (t.start, t.side));
    assert_eq!(side(0), Some((0, HintSide::Start)));
    assert_eq!(side(3), Some((0, HintSide::Start)));
    assert_eq!(side(4), Some((0, HintSide::End)), "the keyframe it ends on");
    assert_eq!(side(5), None, "after the end keyframe there is no tween");
}

#[test]
fn a_new_hint_sits_at_both_centres_and_is_unplaced() {
    let mut f = tweened();
    run!(f, add(f.session.document(), f.scene, f.layer, 0));
    let v = view_at(&f, 0);
    assert_eq!(v.hints.len(), 1);
    let first = v.hints[0];
    assert_eq!(first.letter, 'a');
    assert_eq!(first.start, DVec2::new(5.0, 5.0));
    assert_eq!(first.end, DVec2::new(55.0, 5.0));
    assert!(
        !first.start_placed && !first.end_placed,
        "centres are not on an edge"
    );
}

#[test]
fn dragging_a_point_snaps_it_to_the_outline_and_places_it() {
    let mut f = tweened();
    run!(f, add(f.session.document(), f.scene, f.layer, 0));
    // Dropped near the bottom edge of the start square: it lands on that edge.
    run!(
        f,
        move_hint(
            f.session.document(),
            f.scene,
            f.layer,
            0,
            0,
            HintSide::Start,
            DVec2::new(3.0, -2.0)
        )
    );
    let first = view_at(&f, 0).hints[0];
    assert!(
        (first.start - DVec2::new(3.0, 0.0)).length() < 1e-6,
        "snapped: {:?}",
        first.start
    );
    assert!(first.start_placed);
    assert!(!first.end_placed, "the other end is untouched");
    // The end point snaps on the end shape's own outline, from the keyframe it ends on.
    run!(
        f,
        move_hint(
            f.session.document(),
            f.scene,
            f.layer,
            4,
            0,
            HintSide::End,
            DVec2::new(65.0, 20.0)
        )
    );
    let first = view_at(&f, 0).hints[0];
    assert!(
        (first.end - DVec2::new(60.0, 10.0)).length() < 1e-6,
        "{:?}",
        first.end
    );
    assert!(first.end_placed);
}

#[test]
fn removing_a_hint_moves_the_later_letters_down() {
    let mut f = tweened();
    for _ in 0..3 {
        run!(f, add(f.session.document(), f.scene, f.layer, 0));
    }
    let before: Vec<DVec2> = view_at(&f, 0).hints.iter().map(|h| h.start).collect();
    run!(f, remove(f.session.document(), f.scene, f.layer, 0, 0));
    let after = view_at(&f, 0).hints;
    assert_eq!(
        after.iter().map(|h| h.letter).collect::<Vec<_>>(),
        vec!['a', 'b']
    );
    assert_eq!(after[0].start, before[1], "b is now a");
    assert_eq!(
        remove(f.session.document(), f.scene, f.layer, 0, 9),
        Err(HintToolError::NoSuchHint('j'))
    );
}

#[test]
fn clear_takes_them_all_away_and_undo_brings_them_back() {
    let mut f = tweened();
    run!(f, add(f.session.document(), f.scene, f.layer, 0));
    run!(f, add(f.session.document(), f.scene, f.layer, 4));
    assert_eq!(view_at(&f, 0).hints.len(), 2);
    run!(f, clear(f.session.document(), f.scene, f.layer, 0));
    assert!(view_at(&f, 0).hints.is_empty());
    assert!(f.session.undo(), "a clear is one undo step");
    assert_eq!(view_at(&f, 0).hints.len(), 2);
}

#[test]
fn a_frame_in_no_shape_tween_is_refused() {
    let f = tweened();
    assert_eq!(
        add(f.session.document(), f.scene, f.layer, 5),
        Err(HintToolError::NoShapeTween)
    );
}

#[test]
fn a_locked_layer_is_refused() {
    let mut f = tweened();
    f.session
        .apply([Command::UpdateLayer {
            scene: f.scene,
            layer: f.layer,
            change: LayerChange::Locked(true),
        }])
        .expect("lock");
    assert_eq!(
        add(f.session.document(), f.scene, f.layer, 0),
        Err(HintToolError::Locked)
    );
}

#[test]
fn no_more_than_the_letters_a_to_z() {
    let mut f = tweened();
    for _ in 0..MAX_SHAPE_HINTS {
        run!(f, add(f.session.document(), f.scene, f.layer, 0));
    }
    assert_eq!(
        add(f.session.document(), f.scene, f.layer, 0),
        Err(HintToolError::Full)
    );
    assert_eq!(view_at(&f, 0).hints.len(), MAX_SHAPE_HINTS);
}
