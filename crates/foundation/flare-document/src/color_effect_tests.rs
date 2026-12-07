#![allow(clippy::expect_used)]

use flare_core::Rgba8;

use super::*;

const GREY: Rgba8 = Rgba8::new(100, 150, 200, 128);

#[test]
fn no_effect_leaves_every_color_alone() {
    let transform = ColorEffect::None.transform();
    assert!(transform.is_identity());
    assert_eq!(transform.apply(GREY), GREY);
}

#[test]
fn full_brightness_is_white_and_none_is_black_and_alpha_is_kept() {
    let white = ColorEffect::Brightness(1.0).transform().apply(GREY);
    assert_eq!(white, Rgba8::new(255, 255, 255, 128));
    let black = ColorEffect::Brightness(-1.0).transform().apply(GREY);
    assert_eq!(black, Rgba8::new(0, 0, 0, 128));
    let half = ColorEffect::Brightness(-0.5).transform().apply(GREY);
    assert_eq!(half, Rgba8::new(50, 75, 100, 128));
}

#[test]
fn a_tint_mixes_its_color_in_by_its_amount_and_ignores_its_own_alpha() {
    let red = Rgba8::new(255, 0, 0, 0);
    let half = ColorEffect::Tint {
        color: red,
        amount: 0.5,
    };
    assert_eq!(half.transform().apply(GREY), Rgba8::new(178, 75, 100, 128));
    let full = ColorEffect::Tint {
        color: red,
        amount: 1.0,
    };
    assert_eq!(full.transform().apply(GREY), Rgba8::new(255, 0, 0, 128));
}

#[test]
fn alpha_scales_only_the_alpha() {
    let faded = ColorEffect::Alpha(0.25).transform().apply(GREY);
    assert_eq!(faded, Rgba8::new(100, 150, 200, 32));
}

#[test]
fn advanced_clamps_results_to_the_channel_range() {
    let transform = ColorTransform {
        multiply: [-1.0, 1.0, 1.0, 1.0],
        add: [0.0, 255.0, -255.0, 0.0],
    };
    let out = ColorEffect::Advanced(transform).transform().apply(GREY);
    assert_eq!(out, Rgba8::new(0, 255, 0, 128));
}

#[test]
fn an_inner_effect_then_an_outer_one_is_one_transform() {
    let inner = ColorEffect::Tint {
        color: Rgba8::opaque(0, 0, 255),
        amount: 0.5,
    }
    .transform();
    let outer = ColorEffect::Brightness(-0.5).transform();
    let both = inner.then(outer);
    assert_eq!(both.apply(GREY), outer.apply(inner.apply(GREY)));
}

#[test]
fn lerp_reaches_both_ends_and_the_middle() {
    let a = ColorEffect::Alpha(1.0).transform();
    let b = ColorEffect::Alpha(0.0).transform();
    assert_eq!(a.lerp(b, 0.0), a);
    assert_eq!(a.lerp(b, 1.0), b);
    assert_eq!(a.lerp(b, 0.5).apply(Rgba8::new(0, 0, 0, 200)).a, 100);
}

#[test]
fn values_out_of_range_or_not_finite_are_refused() {
    let refused = [
        (ColorEffect::Brightness(1.5), ColorEffectError::Brightness),
        (
            ColorEffect::Brightness(f32::NAN),
            ColorEffectError::NotFinite,
        ),
        (ColorEffect::Alpha(-0.1), ColorEffectError::Alpha),
        (
            ColorEffect::Tint {
                color: GREY,
                amount: 2.0,
            },
            ColorEffectError::TintAmount,
        ),
        (
            ColorEffect::Advanced(ColorTransform {
                multiply: [1.0, 1.0, 1.5, 1.0],
                add: [0.0; 4],
            }),
            ColorEffectError::Multiplier,
        ),
        (
            ColorEffect::Advanced(ColorTransform {
                multiply: [1.0; 4],
                add: [0.0, 0.0, 0.0, 300.0],
            }),
            ColorEffectError::Offset,
        ),
        (
            ColorEffect::Advanced(ColorTransform {
                multiply: [1.0; 4],
                add: [f32::INFINITY, 0.0, 0.0, 0.0],
            }),
            ColorEffectError::NotFinite,
        ),
    ];
    for (effect, error) in refused {
        assert_eq!(effect.validate(), Err(error), "{effect:?}");
    }
    assert_eq!(ColorEffect::Brightness(-1.0).validate(), Ok(()));
}

#[test]
fn an_instance_holds_only_a_valid_effect() {
    use crate::Instance;
    use flare_core::{InstanceId, SymbolId, Transform2D};
    let instance = Instance::new(InstanceId::new(), SymbolId::new(), Transform2D::IDENTITY);
    assert_eq!(instance.color_effect(), ColorEffect::None);
    assert!(
        instance
            .clone()
            .with_color_effect(ColorEffect::Alpha(2.0))
            .is_err()
    );
    let faded = instance
        .with_color_effect(ColorEffect::Alpha(0.5))
        .expect("valid");
    assert_eq!(faded.color_effect(), ColorEffect::Alpha(0.5));
}

#[test]
fn switching_style_keeps_the_look_or_changes_nothing() {
    let tint = ColorEffect::Tint {
        color: Rgba8::opaque(10, 20, 30),
        amount: 0.4,
    };
    let advanced = tint.restyled("advanced").expect("style");
    assert_eq!(advanced.transform(), tint.transform());
    assert_eq!(advanced.validate(), Ok(()));
    for style in COLOR_STYLES {
        let fresh = ColorEffect::None.restyled(style).expect("style");
        assert_eq!(fresh.style(), style);
        assert!(fresh.transform().is_identity(), "{style} starts unchanged");
    }
    assert_eq!(tint.restyled("sepia"), None);
}

#[test]
fn part_of_the_way_between_two_effects_keeps_the_style_when_it_can() {
    let half = ColorEffect::Alpha(0.0).between(ColorEffect::Alpha(1.0), 0.5);
    assert_eq!(half, ColorEffect::Alpha(0.5));
    assert_eq!(
        ColorEffect::Brightness(-0.5).between(ColorEffect::Brightness(0.5), 0.25),
        ColorEffect::Brightness(-0.25)
    );
    let tint = ColorEffect::Tint {
        color: Rgba8::opaque(200, 0, 0),
        amount: 0.5,
    };
    assert_eq!(tint.between(tint, 0.7), tint, "the same effect stays");
    // Two styles meet in what they do to the channels, and stay within Advanced's ranges.
    let mixed = ColorEffect::None.between(tint, 0.5);
    assert_eq!(
        mixed,
        ColorEffect::Advanced(ColorEffect::None.transform().lerp(tint.transform(), 0.5))
    );
    assert_eq!(mixed.validate(), Ok(()));
    assert_ne!(
        mixed.transform(),
        tint.transform(),
        "half way, not all the way"
    );
}
