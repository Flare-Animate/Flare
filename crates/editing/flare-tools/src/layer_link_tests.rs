#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::{InstanceId, SymbolId};
use flare_document::{Content, FrameSpan, Instance, Layer, Symbol, Timeline, Tween};
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

/// An arm: an instance on the fixture's layer that tweens from where it is at frame 0 to
/// (100, 0), mirrored, at frame 6. And a hand: a rectangle on a layer of its own.
fn arm_and_hand() -> (Fixture, LayerId) {
    let mut f = fixture();
    let symbol = SymbolId::new();
    let inner = Layer::new(
        LayerId::new(),
        "I",
        vec![rect_span(0, 1, 0.0, 0.0, 40.0, 10.0)],
    )
    .expect("layer");
    f.session
        .apply([Command::AddSymbol(Symbol::new(
            symbol,
            "Arm",
            Timeline::new(vec![inner]),
        ))])
        .expect("symbol");
    let at = |matrix| {
        Content::Instance(Instance::new(
            InstanceId::new(),
            symbol,
            Transform2D::new(matrix).expect("finite"),
        ))
    };
    let six = NonZeroU32::new(6).expect("nonzero");
    add(
        &mut f,
        FrameSpan::new(0, six, at(DAffine2::IDENTITY)).with_tween(Tween::Linear),
    );
    let mirrored = DAffine2::from_translation(DVec2::new(100.0, 0.0))
        * DAffine2::from_scale(DVec2::new(-1.0, 1.0));
    add(&mut f, FrameSpan::new(6, NonZeroU32::MIN, at(mirrored)));
    let hand = add_on_new_layer(&mut f, rect_span(0, 7, 50.0, 0.0, 10.0, 10.0)).layer;
    (f, hand)
}

/// Where the hand's rectangle is drawn at `frame`.
fn hand_at(f: &Fixture, frame: u32) -> DAffine2 {
    let drawn = flare_eval::evaluate_frame(f.session.document(), f.scene, frame).expect("frame");
    // The arm's symbol draws one shape and the hand one; the hand is under the arm's layer.
    drawn
        .shapes
        .iter()
        .find(|s| s.path.is_empty())
        .expect("the hand")
        .transform
}

fn close(a: DAffine2, b: DAffine2) -> bool {
    a.abs_diff_eq(b, 1e-6)
}

#[test]
fn a_hand_that_follows_the_arm_moves_and_mirrors_with_it_and_making_the_link_moves_nothing() {
    let (mut f, hand) = arm_and_hand();
    let commands = follow(f.session.document(), f.scene, hand, Some(f.layer), 0).expect("follows");
    f.session.apply(commands).expect("apply");
    assert!(close(hand_at(&f, 0), DAffine2::IDENTITY));
    let mirrored = DAffine2::from_translation(DVec2::new(100.0, 0.0))
        * DAffine2::from_scale(DVec2::new(-1.0, 1.0));
    assert!(close(hand_at(&f, 6), mirrored), "{:?}", hand_at(&f, 6));
    // In between it rides the tween.
    assert!(!close(hand_at(&f, 3), DAffine2::IDENTITY));

    // Linked again where the arm is mirrored, nothing jumps there.
    let commands = follow(f.session.document(), f.scene, hand, None, 0).expect("unlinks");
    f.session.apply(commands).expect("apply");
    let commands = follow(f.session.document(), f.scene, hand, Some(f.layer), 6).expect("follows");
    f.session.apply(commands).expect("apply");
    assert!(close(hand_at(&f, 6), DAffine2::IDENTITY));
    assert!(close(hand_at(&f, 0), mirrored.inverse()));
}

#[test]
fn a_loop_and_a_layer_with_no_instance_are_refused() {
    let (mut f, hand) = arm_and_hand();
    let doc = f.session.document();
    assert_eq!(
        follow(doc, f.scene, f.layer, Some(hand), 0),
        Err(LinkRefusal::NoInstance(0))
    );
    assert_eq!(
        follow(doc, f.scene, hand, Some(hand), 0),
        Err(LinkRefusal::Loop)
    );
    let commands = follow(doc, f.scene, hand, Some(f.layer), 0).expect("follows");
    f.session.apply(commands).expect("apply");
    let doc = f.session.document();
    assert_eq!(
        follow(doc, f.scene, f.layer, Some(hand), 0),
        Err(LinkRefusal::Loop)
    );
    assert!(!candidates(doc, f.scene, f.layer).contains(&hand));
    assert_eq!(followers(doc, f.scene, f.layer), vec![hand]);
    // Following the same layer again changes nothing.
    assert!(
        follow(doc, f.scene, hand, Some(f.layer), 3)
            .expect("fine")
            .is_empty()
    );
}
