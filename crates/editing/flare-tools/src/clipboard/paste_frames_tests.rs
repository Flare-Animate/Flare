//! Pasting onto a run of frames: every frame of it shows a copy where the original was, no frame
//! before it does, and a keyframe it lands on keeps its length.
#![allow(clippy::expect_used)]

use flare_commands::Command;
use flare_document::{Content, Tween};

use super::*;
use crate::ops::{ClipItem, SpanRef, copy_span, span_bounds};
use crate::test_support::*;

/// A 10 by 10 square at (30, 40) drawn on frame 0, copied.
fn copied_square(f: &mut Fixture) -> ClipItem {
    add(f, rect_span(0, 1, 30.0, 40.0, 10.0, 10.0));
    copy_span(f.session.document(), f.scene, at(f, 0)).expect("copied")
}

fn paste(f: &mut Fixture, item: &ClipItem, run: (u32, u32)) -> Result<DrawPlan, PasteRefusal> {
    let plan = paste_into_frames(
        f.session.document(),
        f.scene,
        Target::Layer(f.layer),
        std::slice::from_ref(item),
        run,
        DVec2::ZERO,
        "Layer 1",
    )?;
    f.session.apply(plan.commands.clone()).expect("applies");
    Ok(plan)
}

/// The first frame and length of each keyframe of the layer, and how many things it holds.
fn spans(f: &Fixture) -> Vec<(u32, u32, usize)> {
    f.session.document().scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get(), s.element_count()))
        .collect()
}

#[test]
fn each_drawn_frame_gets_a_copy_in_the_same_place() {
    let mut f = fixture();
    let square = copied_square(&mut f);
    for frame in 1..4 {
        add(&mut f, rect_span(frame, 1, 0.0, 0.0, 5.0, 5.0));
    }
    let original = span_bounds(f.session.document(), f.scene, at(&f, 0)).expect("bounds");
    let plan = paste(&mut f, &square, (1, 3)).expect("pasted");
    assert_eq!(spans(&f), vec![(0, 1, 1), (1, 1, 2), (2, 1, 2), (3, 1, 2)]);
    for frame in 1..4 {
        let copy = SpanRef {
            layer: f.layer,
            start: frame,
            element: 1,
        };
        let bounds = span_bounds(f.session.document(), f.scene, copy).expect("bounds");
        assert_eq!(bounds, original, "frame {frame} keeps the place");
    }
    let starts: Vec<u32> = plan.placed.iter().map(|p| p.start).collect();
    assert_eq!(starts, vec![1, 2, 3], "every copy, first frame first");
    assert!(f.session.undo(), "one undo step");
    assert_eq!(spans(&f), vec![(0, 1, 1), (1, 1, 1), (2, 1, 1), (3, 1, 1)]);
}

/// A layer with one drawn keyframe on frames 0 to 9, and a square copied from elsewhere.
fn one_long_keyframe(f: &mut Fixture) -> ClipItem {
    let square = copied_square(f);
    f.session
        .apply([Command::RemoveSpan {
            scene: f.scene,
            layer: f.layer,
            start: 0,
        }])
        .expect("cleared");
    add(f, rect_span(0, 10, 0.0, 0.0, 5.0, 5.0));
    square
}

#[test]
fn pasting_on_a_keyframe_changes_it_and_leaves_the_frames_after_it_held() {
    let mut f = fixture();
    let square = one_long_keyframe(&mut f);
    paste(&mut f, &square, (0, 0)).expect("pasted");
    assert_eq!(
        spans(&f),
        vec![(0, 10, 2)],
        "the frames after the keyframe show the paste and are not keyframes of their own"
    );
    paste(&mut f, &square, (0, 4)).expect("pasted on a run inside it");
    assert_eq!(spans(&f), vec![(0, 10, 3)], "one copy, still one keyframe");
}

#[test]
fn a_keyframe_held_from_before_the_run_is_split_only_at_its_start() {
    let mut f = fixture();
    let square = one_long_keyframe(&mut f);
    let held = f.session.document().scenes()[0].timeline().layers()[0].spans()[0].clone();
    paste(&mut f, &square, (3, 5)).expect("pasted");
    assert_eq!(spans(&f), vec![(0, 3, 1), (3, 7, 2)]);
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    assert_eq!(
        layer.spans()[0].elements().next(),
        held.elements().next(),
        "the frames before keep the drawing as it was"
    );
    assert_ne!(
        layer.spans()[1].elements().next(),
        held.elements().next(),
        "the new keyframe holds a copy of its own"
    );
}

#[test]
fn a_keyframe_held_inside_the_run_takes_one_copy_and_empty_frames_get_one_too() {
    let mut f = fixture();
    let square = copied_square(&mut f);
    add(&mut f, rect_span(2, 3, 0.0, 0.0, 5.0, 5.0));
    // Frames 1, 5 and 6 have no keyframe; 2 to 4 are held by one.
    paste(&mut f, &square, (1, 6)).expect("pasted");
    assert_eq!(spans(&f), vec![(0, 1, 1), (1, 1, 1), (2, 3, 2), (5, 2, 1)]);
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    assert!(matches!(layer.spans()[1].content(), Content::Shape(_)));
    assert!(matches!(layer.spans()[3].content(), Content::Shape(_)));
}

#[test]
fn a_new_layer_is_made_when_there_is_none_to_paste_on() {
    let mut f = fixture();
    let square = copied_square(&mut f);
    let plan = paste_into_frames(
        f.session.document(),
        f.scene,
        Target::Layer(flare_core::LayerId::new()),
        std::slice::from_ref(&square),
        (0, 1),
        DVec2::ZERO,
        "Layer 2",
    );
    assert_eq!(
        plan.map(|_| ()),
        Err(PasteRefusal::Layer(DrawRefusal::NoSuchLayer))
    );
    f.session
        .apply([Command::RemoveLayer {
            scene: f.scene,
            layer: f.layer,
        }])
        .expect("no layers left");
    let plan = paste_into_frames(
        f.session.document(),
        f.scene,
        Target::Default,
        std::slice::from_ref(&square),
        (2, 3),
        DVec2::ZERO,
        "Layer 2",
    )
    .expect("pasted");
    f.session.apply(plan.commands).expect("applies");
    let layers = f.session.document().scenes()[0].timeline().layers();
    assert_eq!(layers[0].name(), "Layer 2");
    assert_eq!(spans(&f), vec![(2, 2, 1)]);
}

#[test]
fn tweens_locked_layers_and_too_many_frames_are_refused_and_change_nothing() {
    let mut f = fixture();
    let square = copied_square(&mut f);
    add(
        &mut f,
        rect_span(1, 6, 0.0, 0.0, 5.0, 5.0).with_tween(Tween::Shape),
    );
    let before = f.session.document().clone();
    assert_eq!(
        paste(&mut f, &square, (2, 3)).map(|_| ()),
        Err(PasteRefusal::Layer(DrawRefusal::Held)),
        "a tween is not cut in two"
    );
    assert_eq!(
        paste(&mut f, &square, (0, MAX_PASTE_FRAMES)).map(|_| ()),
        Err(PasteRefusal::TooManyFrames)
    );
    assert_eq!(
        paste(&mut f, &square, (3, 2)).map(|_| ()),
        Err(PasteRefusal::TooManyFrames)
    );
    f.session
        .apply([Command::UpdateLayer {
            scene: f.scene,
            layer: f.layer,
            change: flare_commands::LayerChange::Locked(true),
        }])
        .expect("locked");
    assert_eq!(
        paste(&mut f, &square, (0, 0)).map(|_| ()),
        Err(PasteRefusal::Layer(DrawRefusal::Locked))
    );
    assert!(f.session.undo());
    assert_eq!(f.session.document(), &before);
}

#[test]
fn copying_a_frame_takes_everything_its_keyframe_shows() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 3, 30.0, 40.0, 10.0, 10.0));
    let square = copy_span(f.session.document(), f.scene, at(&f, 0)).expect("copied");
    paste(&mut f, &square, (0, 2)).expect("a second square");
    let copied = copy_frame(f.session.document(), f.scene, f.layer, 2);
    assert_eq!(copied.len(), 2, "both, from a frame the keyframe holds");
    assert!(copy_frame(f.session.document(), f.scene, f.layer, 9).is_empty());
    let none = copy_frame(f.session.document(), f.scene, flare_core::LayerId::new(), 0);
    assert!(none.is_empty());
}
