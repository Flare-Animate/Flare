//! Tests of the Edit Ease window's curves and names.
#![allow(clippy::expect_used)]

use super::*;

#[test]
fn a_classic_ease_made_custom_starts_as_the_very_same_curve() {
    for ease in [-100, -40, 0, 55, 100] {
        let classic = Ease::Classic(ease);
        let bezier = custom(classic.handles()).expect("valid handles");
        for i in 0..=20 {
            let t = f64::from(i) / 20.0;
            let (a, b) = (classic.fraction(t), bezier.fraction(t));
            assert!((a - b).abs() < 1e-6, "ease {ease} at {t}: {a} and {b}");
        }
    }
}

#[test]
fn a_custom_ease_follows_its_handles_and_may_overshoot() {
    // Both handles pulled above the top: the tween goes past its end and comes back.
    let springy = custom([0.3, 1.6, -0.3, 0.4]).expect("valid");
    let peak = (0..=50)
        .map(|i| springy.fraction(f64::from(i) / 50.0))
        .fold(0.0, f64::max);
    assert!(peak > 1.05, "overshoots: {peak}");
    assert!((springy.fraction(0.0)).abs() < 1e-9 && (springy.fraction(1.0) - 1.0).abs() < 1e-9);
}

#[test]
fn the_summary_names_the_ease_as_the_presets_do() {
    let name = |i: Option<SpanInterp>| ease_summary(i, "Classic", "Custom", "Hold");
    assert_eq!(name(None), "Classic");
    assert_eq!(
        name(preset(Interpolation::Back, Easing::Out, Params::default())),
        "Back Out"
    );
    assert_eq!(
        name(preset(
            Interpolation::Elastic,
            Easing::InOut,
            Params::default()
        )),
        "Elastic In-Out"
    );
    assert_eq!(
        name(preset(
            Interpolation::Linear,
            Easing::Auto,
            Params::default()
        )),
        "Linear"
    );
    assert_eq!(
        name(preset(
            Interpolation::Constant,
            Easing::Auto,
            Params::default()
        )),
        "Hold"
    );
    assert_eq!(name(custom([0.4, 0.0, -0.2, 0.0])), "Custom");
}

#[test]
fn every_preset_of_the_gallery_is_a_valid_ease_from_start_to_end() {
    for family in FAMILIES {
        for easing in EASINGS {
            let interp = preset(family, easing, Params::default()).expect("valid");
            assert!(interp.fraction(0.0).abs() < 1e-9, "{family:?} {easing:?}");
            assert!(
                (interp.fraction(1.0) - 1.0).abs() < 1e-9,
                "{family:?} {easing:?}"
            );
        }
    }
}
