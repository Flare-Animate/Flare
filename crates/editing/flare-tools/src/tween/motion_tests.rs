//! Create Motion Tween as Animate's, and a keyframe started by moving the tweened thing part of
//! the way along: a ball is dropped by tweening it and dragging it down at the frame it lands.
#![allow(clippy::expect_used)]

use flare_commands::{Command, LayerChange};
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{Content, FrameSpan, Instance, Layer, Symbol, Timeline, Tween};
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

use super::*;
use crate::ops::{transform_many_at, translate_many_at};
use crate::test_support::*;

/// (start, length, tween) of each span on the fixture's layer.
fn spans(f: &Fixture) -> Vec<(u32, u32, Tween)> {
    f.session.document().scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get(), s.tween()))
        .collect()
}

/// Where the one instance on the stage is at `frame`.
fn placed_at(f: &Fixture, frame: u32) -> DVec2 {
    let placed = flare_eval::evaluate(f.session.document(), f.scene, frame).expect("eval");
    assert_eq!(placed.len(), 1, "one instance at frame {frame}");
    placed[0].transform.translation
}

fn tween(f: &mut Fixture, start: u32) -> MotionTween {
    let made =
        create_motion_tween(f.session.document(), f.scene, at(f, start), "Ball").expect("tween");
    f.session.apply(made.commands.clone()).expect("apply");
    made
}

/// An instance of a new symbol at `x`, from `start` for `length` frames.
fn instance_span(f: &mut Fixture, symbol: SymbolId, start: u32, length: u32, x: f64) {
    let place = Transform2D::new(DAffine2::from_translation(DVec2::new(x, 0.0))).expect("finite");
    let instance = Instance::new(InstanceId::new(), symbol, place);
    let length = NonZeroU32::new(length).expect("nonzero");
    add(
        f,
        FrameSpan::new(start, length, Content::Instance(instance)),
    );
}

fn with_symbol(f: &mut Fixture) -> SymbolId {
    let symbol = SymbolId::new();
    f.session
        .apply([Command::AddSymbol(Symbol::new(
            symbol,
            "Art",
            Timeline::default(),
        ))])
        .expect("symbol");
    symbol
}

#[test]
fn a_drawing_is_made_a_symbol_in_place_and_given_a_second_to_move() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 40.0, 20.0, 20.0, 20.0));
    let made = tween(&mut f, 0);
    let symbol = made.symbol.expect("made a symbol");
    assert_eq!(made.frames, 24, "a second at 24 frames a second");
    assert_eq!(spans(&f), vec![(0, 24, Tween::Linear)]);
    let doc = f.session.document();
    assert!(doc.symbol(symbol).is_some());
    // The registration point is the drawing's middle, and the drawing has not moved.
    assert_eq!(placed_at(&f, 0), DVec2::new(50.0, 30.0));
    let b = bounds(&f, 0);
    assert!((b.min.x - 40.0).abs() < 1e-3 && (b.max.y - 40.0).abs() < 1e-3);
    f.session.undo();
    assert_eq!(spans(&f), vec![(0, 1, Tween::None)], "one undo step");
    assert!(f.session.document().symbol(symbol).is_none());
}

#[test]
fn dragging_it_where_it_lands_starts_a_keyframe_and_the_tween_runs_to_it() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 40.0, 20.0, 20.0, 20.0));
    tween(&mut f, 0);
    let (commands, refs) = translate_many_at(
        f.session.document(),
        f.scene,
        &[at(&f, 0)],
        23,
        DVec2::new(0.0, 230.0),
    )
    .expect("drop");
    assert_eq!(
        refs[0].start, 23,
        "the selection follows to the new keyframe"
    );
    f.session.apply(commands).expect("apply");
    assert_eq!(
        spans(&f),
        vec![(0, 23, Tween::Linear), (23, 1, Tween::Linear)]
    );
    assert_eq!(
        placed_at(&f, 0),
        DVec2::new(50.0, 30.0),
        "it starts where it was"
    );
    assert_eq!(placed_at(&f, 23), DVec2::new(50.0, 260.0));
    let half = placed_at(&f, 10);
    assert!(
        (half.y - (30.0 + 230.0 * 10.0 / 23.0)).abs() < 1e-6,
        "{half:?}"
    );
    f.session.undo();
    assert_eq!(spans(&f), vec![(0, 24, Tween::Linear)], "one undo step");
}

#[test]
fn a_change_part_of_the_way_keeps_the_pose_the_tween_showed_there() {
    let mut f = fixture();
    let art = with_symbol(&mut f);
    instance_span(&mut f, art, 0, 10, 0.0);
    instance_span(&mut f, art, 10, 1, 100.0);
    tween(&mut f, 0);
    let (commands, _) = translate_many_at(
        f.session.document(),
        f.scene,
        &[at(&f, 0)],
        5,
        DVec2::new(0.0, 50.0),
    )
    .expect("move");
    f.session.apply(commands).expect("apply");
    assert_eq!(placed_at(&f, 5), DVec2::new(50.0, 50.0));
    assert_eq!(
        placed_at(&f, 2),
        DVec2::new(20.0, 20.0),
        "on its way to the new one"
    );
    assert_eq!(
        placed_at(&f, 10),
        DVec2::new(100.0, 0.0),
        "the last is untouched"
    );
    let on = placed_at(&f, 7);
    assert!((on - DVec2::new(70.0, 30.0)).length() < 1e-6, "{on:?}");
}

#[test]
fn a_scale_at_the_keyframe_itself_changes_it_and_starts_nothing() {
    let mut f = fixture();
    let art = with_symbol(&mut f);
    instance_span(&mut f, art, 0, 10, 0.0);
    tween(&mut f, 0);
    let grow = DAffine2::from_scale(DVec2::new(2.0, 2.0));
    let (commands, refs) =
        transform_many_at(f.session.document(), f.scene, &[at(&f, 0)], 0, grow).expect("scale");
    assert_eq!(refs[0].start, 0);
    f.session.apply(commands).expect("apply");
    assert_eq!(spans(&f), vec![(0, 10, Tween::Linear)]);
}

#[test]
fn a_tween_under_a_motion_guide_is_not_split() {
    let mut f = fixture();
    let art = with_symbol(&mut f);
    // The fixture's layer is the guide; the tween is on a layer added under it.
    let under = Layer::new(LayerId::new(), "Ball", vec![]).expect("layer");
    let layer = under.id();
    let place = Transform2D::IDENTITY;
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(10).expect("nonzero"),
        Content::Instance(Instance::new(InstanceId::new(), art, place)),
    )
    .with_tween(Tween::Linear);
    f.session
        .apply([
            Command::UpdateLayer {
                scene: f.scene,
                layer: f.layer,
                change: LayerChange::Guide(true),
            },
            Command::AddLayer {
                scene: f.scene,
                layer: under,
            },
            Command::InsertSpan {
                scene: f.scene,
                layer,
                span,
            },
        ])
        .expect("guided");
    let ball = SpanRef {
        layer,
        start: 0,
        element: 0,
    };
    let (_, refs) = translate_many_at(
        f.session.document(),
        f.scene,
        &[ball],
        5,
        DVec2::new(0.0, 50.0),
    )
    .expect("move");
    assert_eq!(refs[0].start, 0, "the keyframe itself moves");
}

#[test]
fn a_one_frame_keyframe_is_lengthened_only_into_empty_frames() {
    let mut f = fixture();
    let art = with_symbol(&mut f);
    instance_span(&mut f, art, 0, 1, 0.0);
    instance_span(&mut f, art, 5, 1, 100.0);
    assert_eq!(tween(&mut f, 0).frames, 5, "up to the next keyframe");
    let mut g = fixture();
    let art = with_symbol(&mut g);
    instance_span(&mut g, art, 0, 1, 0.0);
    instance_span(&mut g, art, 1, 1, 100.0);
    assert_eq!(
        tween(&mut g, 0).frames,
        1,
        "the next keyframe is right after it"
    );
    let mut h = fixture();
    let art = with_symbol(&mut h);
    instance_span(&mut h, art, 0, 6, 0.0);
    assert_eq!(
        tween(&mut h, 0).frames,
        6,
        "a longer keyframe keeps its length"
    );
}

#[test]
fn what_cannot_be_tweened_says_why() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    let second = rect_span(0, 4, 20.0, 0.0, 10.0, 10.0);
    let both = f.session.document().scenes()[0].timeline().layers()[0].spans()[0]
        .with_elements(vec![
            f.session.document().scenes()[0].timeline().layers()[0].spans()[0]
                .content()
                .clone(),
            second.content().clone(),
        ])
        .expect("valid")
        .expect("some");
    f.session
        .apply([
            Command::RemoveSpan {
                scene: f.scene,
                layer: f.layer,
                start: 0,
            },
            Command::InsertSpan {
                scene: f.scene,
                layer: f.layer,
                span: both,
            },
        ])
        .expect("two");
    let doc = f.session.document();
    assert_eq!(
        create_motion_tween(doc, f.scene, at(&f, 9), "S"),
        Err(MotionTweenError::NoKeyframe)
    );
    // Two drawings in one keyframe become one symbol, which tweens.
    let made = create_motion_tween(doc, f.scene, at(&f, 0), "S").expect("one symbol of both");
    assert!(made.symbol.is_some());
    f.session.apply(made.commands).expect("apply");
    let span = &f.session.document().scenes()[0].timeline().layers()[0].spans()[0];
    assert_eq!(span.element_count(), 1);
    assert!(matches!(span.content(), Content::Instance(_)));
    assert_eq!(span.tween(), Tween::Linear);
    let mut g = fixture();
    let art = with_symbol(&mut g);
    instance_span(&mut g, art, 0, 4, 0.0);
    tween(&mut g, 0);
    assert_eq!(
        create_motion_tween(g.session.document(), g.scene, at(&g, 0), "S"),
        Err(MotionTweenError::AlreadyTweened)
    );
    // A shape tween is a tween too: making a motion tween would drop it and turn its drawing
    // into a symbol.
    let mut s = fixture();
    add(&mut s, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    let shape = crate::ops::set_tween(s.session.document(), s.scene, at(&s, 0), Tween::Shape)
        .expect("shape tween");
    s.session.apply(shape).expect("apply");
    assert_eq!(
        create_motion_tween(s.session.document(), s.scene, at(&s, 0), "S"),
        Err(MotionTweenError::AlreadyTweened)
    );
    assert!(
        s.session.document().symbols().is_empty(),
        "nothing was made a symbol"
    );
}

#[test]
fn a_second_is_the_frame_rate_within_bounds() {
    let rate = |fps| flare_core::FrameRate::from_per_second(fps).expect("rate");
    assert_eq!(one_second(rate(24.0)), 24);
    assert_eq!(one_second(rate(29.97)), 30);
    assert_eq!(one_second(rate(0.5)), 2);
    assert_eq!(one_second(rate(240.0)), MAX_TWEEN_FRAMES);
}
