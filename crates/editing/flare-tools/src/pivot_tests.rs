#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{Content, FrameSpan, Instance, Layer, Symbol, Timeline};
use glamx::{DAffine2, DVec2};

use super::*;
use crate::test_support::*;

/// An instance moved to (100, 50) and scaled by 2.
fn with_instance(f: &mut Fixture) -> SpanRef {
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
            "Arm",
            Timeline::new(vec![inner]),
        ))])
        .expect("symbol");
    let m = DAffine2::from_translation(DVec2::new(100.0, 50.0))
        * DAffine2::from_scale(DVec2::splat(2.0));
    let instance = Instance::new(
        InstanceId::new(),
        symbol,
        Transform2D::new(m).expect("finite"),
    );
    add(
        f,
        FrameSpan::new(
            0,
            NonZeroU32::new(4).expect("4"),
            Content::Instance(instance),
        ),
    );
    at(f, 0)
}

#[test]
fn a_pivot_set_on_the_stage_is_kept_in_the_symbol_and_follows_the_instance() {
    let mut f = fixture();
    let span = with_instance(&mut f);
    assert_eq!(pivot_of(f.session.document(), f.scene, span, 0), None);
    let commands = set_pivot(
        f.session.document(),
        f.scene,
        span,
        0,
        Some(DVec2::new(104.0, 60.0)),
    )
    .expect("sets");
    f.session.apply(commands).expect("applies");
    let Some(Content::Instance(instance)) = find_element(f.session.document(), f.scene, span)
    else {
        panic!("instance");
    };
    assert_eq!(
        instance.pivot().map(|p| p.as_vec()),
        Some(DVec2::new(2.0, 5.0)),
        "in the symbol's space"
    );
    assert_eq!(
        pivot_of(f.session.document(), f.scene, span, 0),
        Some(Pos2::new(104.0, 60.0))
    );
    assert!(
        set_pivot(
            f.session.document(),
            f.scene,
            span,
            0,
            Some(DVec2::new(104.0, 60.0))
        )
        .is_none(),
        "nothing changes"
    );
    let reset = set_pivot(f.session.document(), f.scene, span, 0, None).expect("resets");
    f.session.apply(reset).expect("applies");
    assert_eq!(pivot_of(f.session.document(), f.scene, span, 0), None);
}

#[test]
fn a_shape_has_no_pivot_of_its_own() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    let span = at(&f, 0);
    assert!(set_pivot(f.session.document(), f.scene, span, 0, Some(DVec2::ZERO)).is_none());
    assert_eq!(pivot_of(f.session.document(), f.scene, span, 0), None);
}
