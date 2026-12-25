//! A classic tween whose parts ease separately: each part follows its own curve.

use super::*;
use flare_document::{PropertyEases, SpanInterp, TweenProperty};
use flare_tween::{Easing, HandleKind, Interpolation, Params};

fn quad_in() -> SpanInterp {
    SpanInterp::new(
        Interpolation::Quad,
        Easing::In,
        HandleKind::AutoClamped,
        [0.0; 4],
        Params::default(),
    )
    .expect("quad in")
}

/// An instance going from x 0 at scale 1 to x 100 at scale 3, over frames 0 to 10.
fn tween(eases: Option<PropertyEases>) -> (Document, SceneId) {
    let symbol = SymbolId::new();
    let grown = Transform2D::new(DAffine2::from_scale_angle_translation(
        DVec2::splat(3.0),
        0.0,
        DVec2::new(100.0, 0.0),
    ))
    .expect("finite");
    let span = |start, duration, transform| {
        FrameSpan::new(
            start,
            NonZeroU32::new(duration).expect("nonzero"),
            Content::Instance(Instance::new(InstanceId::new(), symbol, transform)),
        )
    };
    let scene = timeline(vec![vec![
        span(0, 10, at(0.0))
            .with_tween(Tween::Linear)
            .with_property_eases(eases),
        span(10, 1, grown),
    ]]);
    document(scene, vec![Symbol::new(symbol, "S", timeline(vec![]))])
}

fn placed(doc: &Document, scene: SceneId, frame: u32) -> DAffine2 {
    evaluate_frame(doc, scene, frame).expect("eval").placed[0].transform
}

#[test]
fn the_scale_eases_in_on_its_own_curve_while_the_position_keeps_the_keyframes() {
    let eases = PropertyEases::default().with(TweenProperty::Scale, Some(quad_in()));
    let (doc, scene) = tween(Some(eases));
    let mid = placed(&doc, scene, 5);
    assert!(
        (mid.translation.x - 50.0).abs() < 1e-6,
        "position linear: {}",
        mid.translation.x
    );
    let scale = mid.matrix2.x_axis.length();
    assert!(
        (scale - 1.5).abs() < 1e-6,
        "scale a quarter of the way at half time: {scale}"
    );
    // The ends are the keyframes', whatever the curves.
    assert!((placed(&doc, scene, 0).matrix2.x_axis.length() - 1.0).abs() < 1e-9);
}

#[test]
fn without_separate_eases_every_part_moves_together() {
    let (doc, scene) = tween(None);
    let mid = placed(&doc, scene, 5);
    assert!((mid.translation.x - 50.0).abs() < 1e-6);
    assert!((mid.matrix2.x_axis.length() - 2.0).abs() < 1e-6);
}

#[test]
fn a_reversed_tween_mirrors_each_parts_curve() {
    let eases = PropertyEases::default().with(TweenProperty::Rotation, Some(quad_in()));
    let back = eases.mirrored();
    let curve = back.get(TweenProperty::Rotation).expect("kept");
    assert_eq!(curve.easing(), Easing::Out);
    assert!(back.get(TweenProperty::Position).is_none());
}
