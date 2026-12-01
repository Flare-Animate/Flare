#![allow(clippy::expect_used)]

use crate::color_effect::*;
use crate::test_support::*;
use flare_commands::Command;
use flare_core::{InstanceId, LayerId, Rgba8, SymbolId, Transform2D};
use flare_document::{
    ColorEffect, ColorEffectError, ColorTransform, Content, FrameSpan, Instance, Layer, Symbol,
    Timeline, Tween,
};
use std::num::NonZeroU32;

/// A fixture with a symbol and a tweened instance of it on frames 0 to 5.
fn with_instance() -> Fixture {
    let mut f = fixture();
    let symbol = SymbolId::new();
    let inner = Layer::new(
        LayerId::new(),
        "I",
        vec![rect_span(0, 1, 0.0, 0.0, 10.0, 10.0)],
    )
    .expect("layer");
    f.session
        .apply([Command::AddSymbol(Symbol::new(
            symbol,
            "Ball",
            Timeline::new(vec![inner]),
        ))])
        .expect("symbol");
    let instance = Instance::new(InstanceId::new(), symbol, Transform2D::IDENTITY);
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(6).expect("nonzero"),
        Content::Instance(instance),
    )
    .with_tween(Tween::Linear)
    .with_ease(40);
    add(&mut f, span);
    f
}

#[test]
fn an_effect_is_set_in_one_undo_step_and_everything_else_is_kept() {
    let mut f = with_instance();
    let before = find_span(f.session.document(), f.scene, at(&f, 0))
        .expect("span")
        .clone();
    let red = effect_from(
        "Tint",
        EffectArgs {
            percent: Some(60.0),
            color: Some(Rgba8::opaque(255, 0, 0)),
            ..EffectArgs::default()
        },
    )
    .expect("effect");
    let commands = set_color_effect(f.session.document(), f.scene, at(&f, 0), red)
        .expect("valid")
        .expect("a change");
    f.session.apply(commands).expect("apply");
    let after = find_span(f.session.document(), f.scene, at(&f, 0)).expect("span");
    assert_eq!(
        (after.duration(), after.tween(), after.ease()),
        (before.duration(), before.tween(), before.ease())
    );
    let (Content::Instance(was), Content::Instance(now)) = (before.content(), after.content())
    else {
        panic!("instances");
    };
    assert_eq!(
        (was.id(), was.symbol(), was.transform(), was.playback()),
        (now.id(), now.symbol(), now.transform(), now.playback())
    );
    assert_eq!(
        color_effect_at(f.session.document(), f.scene, at(&f, 0)),
        Some(red)
    );
    // The same effect again is no change.
    assert_eq!(
        set_color_effect(f.session.document(), f.scene, at(&f, 0), red),
        Ok(None)
    );
    assert!(f.session.undo());
    assert_eq!(
        color_effect_at(f.session.document(), f.scene, at(&f, 0)),
        Some(ColorEffect::None)
    );
}

#[test]
fn artwork_and_missing_keyframes_are_refused_by_name() {
    let mut f = with_instance();
    add(&mut f, rect_span(10, 2, 0.0, 0.0, 5.0, 5.0));
    let dim = ColorEffect::Alpha(0.5);
    assert_eq!(
        set_color_effect(f.session.document(), f.scene, at(&f, 10), dim),
        Err(ColorEffectEditError::NotAnInstance(10))
    );
    assert_eq!(
        set_color_effect(f.session.document(), f.scene, at(&f, 50), dim),
        Err(ColorEffectEditError::NoSuchElement(50))
    );
    assert_eq!(
        set_color_effect(
            f.session.document(),
            f.scene,
            at(&f, 0),
            ColorEffect::Alpha(1.5)
        ),
        Err(ColorEffectEditError::Invalid(ColorEffectError::Alpha))
    );
}

#[test]
fn values_are_read_in_animates_units() {
    let args = |percent| EffectArgs {
        percent: Some(percent),
        ..EffectArgs::default()
    };
    assert_eq!(
        effect_from("brightness", args(-40.0)),
        Ok(ColorEffect::Brightness(-0.4))
    );
    assert_eq!(
        effect_from(" ALPHA ", args(25.0)),
        Ok(ColorEffect::Alpha(0.25))
    );
    assert_eq!(
        effect_from("none", EffectArgs::default()),
        Ok(ColorEffect::None)
    );
    let advanced = effect_from(
        "advanced",
        EffectArgs {
            multiply: Some([50.0, 100.0, 100.0, 100.0]),
            add: Some([0.0, 0.0, 255.0, 0.0]),
            ..EffectArgs::default()
        },
    );
    assert_eq!(
        advanced,
        Ok(ColorEffect::Advanced(ColorTransform {
            multiply: [0.5, 1.0, 1.0, 1.0],
            add: [0.0, 0.0, 255.0, 0.0],
        }))
    );
    let identity = effect_from("advanced", EffectArgs::default()).expect("advanced");
    assert!(identity.transform().is_identity());
}

#[test]
fn a_missing_value_an_unknown_style_and_a_value_out_of_range_are_errors() {
    assert!(matches!(
        effect_from(
            "tint",
            EffectArgs {
                percent: Some(50.0),
                ..EffectArgs::default()
            }
        ),
        Err(ColorEffectEditError::Missing {
            what: "a color",
            ..
        })
    ));
    assert!(matches!(
        effect_from("alpha", EffectArgs::default()),
        Err(ColorEffectEditError::Missing { .. })
    ));
    assert_eq!(
        effect_from("sepia", EffectArgs::default()),
        Err(ColorEffectEditError::UnknownStyle("sepia".into()))
    );
    assert_eq!(
        effect_from(
            "brightness",
            EffectArgs {
                percent: Some(150.0),
                ..EffectArgs::default()
            }
        ),
        Err(ColorEffectEditError::Invalid(ColorEffectError::Brightness))
    );
}

#[test]
fn a_description_reads_back_in_the_units_it_was_given() {
    let tint = ColorEffect::Tint {
        color: Rgba8::opaque(255, 128, 0),
        amount: 0.6,
    };
    assert_eq!(
        describe(tint),
        serde_json::json!({ "style": "tint", "percent": 60.0, "color": "#ff8000" })
    );
    assert_eq!(
        describe(ColorEffect::None),
        serde_json::json!({ "style": "none" })
    );
}
