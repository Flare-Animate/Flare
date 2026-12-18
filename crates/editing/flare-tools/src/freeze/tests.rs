#![allow(clippy::expect_used)]

use flare_document::Frozen;

use super::*;
use crate::test_support::{add, fixture, rect_span};

fn target(f: &crate::test_support::Fixture, first: u32, last: u32) -> Vec<FreezeTarget> {
    vec![FreezeTarget {
        layer: f.layer,
        first,
        last,
    }]
}

#[test]
fn only_keyframes_with_a_deformer_or_effects_that_are_not_frozen_are_planned() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 2, 0.0, 0.0, 10.0, 10.0));
    let frozen = Frozen::first(vec![rect_span(2, 2, 0.0, 0.0, 10.0, 10.0)], false).expect("ok");
    add(
        &mut f,
        rect_span(2, 2, 0.0, 0.0, 10.0, 10.0).with_frozen(Some(frozen)),
    );
    let doc = f.session.document();
    assert_eq!(
        plan(doc, f.scene, &target(&f, 0, 9)),
        Err(FreezeError::NothingToFreeze)
    );
}

#[test]
fn the_drawn_frames_must_cover_each_keyframe() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 2, 0.0, 0.0, 10.0, 10.0));
    let work = vec![FreezeWork {
        layer: f.layer,
        span: rect_span(0, 2, 0.0, 0.0, 10.0, 10.0),
        pixels: false,
    }];
    let one = FrozenStep {
        frames: NonZeroU32::MIN,
        look: FrozenLook::Empty,
    };
    let doc = f.session.document();
    assert_eq!(
        freeze_commands(doc, f.scene, &work, vec![vec![one.clone()]]),
        Err(FreezeError::Mismatch)
    );
    assert_eq!(
        freeze_commands(doc, f.scene, &work, vec![]),
        Err(FreezeError::Mismatch)
    );
    let commands =
        freeze_commands(doc, f.scene, &work, vec![vec![one.clone(), one]]).expect("two frames");
    assert_eq!(commands.len(), 3, "out with the keyframe, in with two");
}
