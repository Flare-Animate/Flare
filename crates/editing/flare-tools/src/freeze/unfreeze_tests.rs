#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_document::Frozen;

use super::*;
use crate::test_support::{add, fixture, rect_span};

fn spans(f: &crate::test_support::Fixture) -> Vec<FrameSpan> {
    f.session.document().scenes()[0].timeline().layers()[0]
        .spans()
        .to_vec()
}

fn everything(f: &crate::test_support::Fixture) -> Vec<FreezeTarget> {
    vec![FreezeTarget {
        layer: f.layer,
        first: 0,
        last: 100,
    }]
}

#[test]
fn a_run_split_in_two_and_grown_puts_its_original_back_and_moves_what_follows() {
    let mut f = fixture();
    let original = rect_span(2, 4, 0.0, 0.0, 10.0, 10.0);
    let first = Frozen::first(vec![original.clone()], false).expect("frozen");
    // The run's first keyframe was split (F6), so two keyframes keep the same originals, and a
    // frame was inserted, so the run is now 5 frames long instead of 4.
    add(
        &mut f,
        rect_span(2, 2, 0.0, 0.0, 9.0, 9.0).with_frozen(Some(first.clone())),
    );
    add(
        &mut f,
        rect_span(4, 1, 0.0, 0.0, 9.0, 9.0).with_frozen(Some(first)),
    );
    add(
        &mut f,
        rect_span(5, 2, 0.0, 0.0, 9.0, 9.0).with_frozen(Some(Frozen::later(false))),
    );
    add(&mut f, rect_span(7, 3, 50.0, 0.0, 9.0, 9.0));
    let commands = unfreeze(f.session.document(), f.scene, &everything(&f)).expect("edit");
    f.session.apply(commands).expect("applies");
    let back = spans(&f);
    assert_eq!(back.len(), 2, "{back:?}");
    assert_eq!(back[0], original);
    assert_eq!(
        back[1].start(),
        6,
        "one frame earlier, as the run shrank back by one"
    );
    assert_eq!(back[1].duration(), NonZeroU32::new(3).expect("3"));
}

#[test]
fn a_frozen_keyframe_with_nothing_to_put_back_just_stops_being_frozen() {
    let mut f = fixture();
    add(
        &mut f,
        rect_span(0, 2, 0.0, 0.0, 9.0, 9.0).with_frozen(Some(Frozen::later(true))),
    );
    let commands = unfreeze(f.session.document(), f.scene, &everything(&f)).expect("edit");
    f.session.apply(commands).expect("applies");
    let back = spans(&f);
    assert_eq!(back.len(), 1);
    assert!(back[0].frozen().is_none());
    assert_eq!(back[0].duration(), NonZeroU32::new(2).expect("2"));
}
