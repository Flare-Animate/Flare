#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use crate::{Content, FrameSpan, FreezeError, Frozen};

fn span(start: u32, duration: u32) -> FrameSpan {
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("a duration"),
        Content::Empty,
    )
}

#[test]
fn a_run_keeps_its_originals_and_how_long_they_were() {
    let frozen = Frozen::first(vec![span(4, 3), span(7, 5)], true).expect("valid");
    assert!(frozen.is_first());
    assert!(frozen.effects_drawn());
    assert_eq!(frozen.original().len(), 2);
    assert_eq!(frozen.original_frames(), 8);
    let later = Frozen::later(false);
    assert!(!later.is_first());
    assert_eq!(later.original_frames(), 0);
}

#[test]
fn originals_must_be_there_in_order_and_not_frozen_themselves() {
    assert_eq!(Frozen::first(vec![], false), Err(FreezeError::NoOriginals));
    assert_eq!(
        Frozen::first(vec![span(4, 3), span(5, 2)], false),
        Err(FreezeError::OriginalsOutOfOrder(5))
    );
    let frozen_one = span(0, 1).with_frozen(Some(Frozen::later(false)));
    assert_eq!(
        Frozen::first(vec![frozen_one], false),
        Err(FreezeError::FrozenOriginal)
    );
}

#[test]
fn a_keyframe_rebuilt_from_a_frozen_one_stays_frozen() {
    let frozen = span(0, 2).with_frozen(Some(Frozen::later(true)));
    let rebuilt = span(5, 1).with_motion_of(&frozen);
    assert_eq!(rebuilt.frozen(), Some(&Frozen::later(true)));
    assert!(span(0, 1).frozen().is_none());
}
