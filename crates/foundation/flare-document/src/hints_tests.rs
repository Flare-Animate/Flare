#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::DocumentPoint;

use crate::{
    Content, FrameSpan, HintError, MAX_SHAPE_HINTS, ShapeHint, Tween, hint_index, hint_letter,
};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("a finite point")
}

fn hint(i: f64) -> ShapeHint {
    ShapeHint::new(point(i, 0.0), point(i, 1.0))
}

fn span() -> FrameSpan {
    FrameSpan::new(0, NonZeroU32::new(5).expect("a duration"), Content::Empty)
}

#[test]
fn letters_run_from_a_to_z_and_back() {
    assert_eq!(hint_letter(0), 'a');
    assert_eq!(hint_letter(25), 'z');
    assert_eq!(hint_index("a"), Some(0));
    assert_eq!(hint_index("Z"), Some(25));
    assert_eq!(hint_index("aa"), None);
    assert_eq!(hint_index("1"), None);
    assert_eq!(hint_index(""), None);
}

#[test]
fn a_shape_tween_holds_its_hints_in_order() {
    let hints: Vec<ShapeHint> = (0..3).map(|i| hint(f64::from(i))).collect();
    let span = span()
        .with_tween(Tween::Shape)
        .with_hints(hints.clone())
        .expect("hints on a shape tween");
    assert_eq!(span.hints(), hints.as_slice());
}

#[test]
fn hints_need_a_shape_tween() {
    let refused = span().with_tween(Tween::Linear).with_hints(vec![hint(1.0)]);
    assert_eq!(refused.err(), Some(HintError::NotShapeTween));
    // No hints are always fine, on any span.
    assert!(span().with_hints(Vec::new()).is_ok());
}

#[test]
fn a_list_past_the_letters_is_refused() {
    let full: Vec<ShapeHint> = (0..MAX_SHAPE_HINTS).map(|i| hint(i as f64)).collect();
    assert!(
        span()
            .with_tween(Tween::Shape)
            .with_hints(full.clone())
            .is_ok()
    );
    let mut too_many = full;
    too_many.push(hint(99.0));
    assert_eq!(
        span().with_tween(Tween::Shape).with_hints(too_many).err(),
        Some(HintError::TooMany)
    );
}

#[test]
fn leaving_the_shape_tween_drops_the_hints() {
    let shaped = span()
        .with_tween(Tween::Shape)
        .with_hints(vec![hint(1.0)])
        .expect("hints");
    assert!(shaped.clone().with_tween(Tween::Linear).hints().is_empty());
    assert!(shaped.clone().with_tween(Tween::None).hints().is_empty());
    assert!(shaped.clone().held().hints().is_empty());
    assert_eq!(shaped.with_tween(Tween::Shape).hints().len(), 1);
}

#[test]
fn a_rebuilt_span_takes_the_hints_of_the_one_it_replaces() {
    let shaped = span()
        .with_tween(Tween::Shape)
        .with_hints(vec![hint(2.0)])
        .expect("hints");
    let moved = FrameSpan::new(3, NonZeroU32::new(2).expect("a duration"), Content::Empty)
        .with_motion_of(&shaped);
    assert_eq!(moved.hints(), shaped.hints());
    assert_eq!(moved.tween(), Tween::Shape);
}

#[test]
fn a_hint_moves_its_start_and_end_on_their_own() {
    let moved = hint(1.0).with_start(point(4.0, 4.0));
    assert_eq!(moved.start(), point(4.0, 4.0));
    assert_eq!(moved.end(), point(1.0, 1.0));
    assert_eq!(moved.with_end(point(7.0, 7.0)).end(), point(7.0, 7.0));
}
