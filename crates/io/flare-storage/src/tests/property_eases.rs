use super::*;
use flare_core::{InstanceId, SymbolId, Transform2D};
use flare_document::{Instance, PropertyEases, SpanInterp, Symbol, Tween, TweenProperty};
use flare_tween::{Easing, HandleKind, Interpolation, Params};

#[test]
fn a_tweens_separate_eases_are_kept_curve_for_curve() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("eases.flare");
    let back = SpanInterp::new(
        Interpolation::Back,
        Easing::Out,
        HandleKind::AutoClamped,
        [0.0; 4],
        Params {
            back_overshoot: 3.5,
            ..Params::default()
        },
    )
    .expect("back");
    let custom = SpanInterp::new(
        Interpolation::Bezier,
        Easing::Auto,
        HandleKind::Free,
        [0.2, 1.4, -0.3, 0.1],
        Params::default(),
    )
    .expect("custom");
    let eases = PropertyEases::default()
        .with(TweenProperty::Position, Some(back))
        .with(TweenProperty::Color, Some(custom));
    let symbol = SymbolId::new();
    let span = |start, eases| {
        FrameSpan::new(
            start,
            NonZeroU32::new(4).expect("four"),
            Content::Instance(Instance::new(
                InstanceId::new(),
                symbol,
                Transform2D::IDENTITY,
            )),
        )
        .with_tween(Tween::Linear)
        .with_property_eases(eases)
    };
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![span(0, Some(eases)), span(4, None)],
    )
    .expect("layer");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![Symbol::new(symbol, "S", Timeline::new(vec![]))],
    )
    .expect("document");
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let spans = loaded.scenes()[0].timeline().layers()[0].spans();
    assert_eq!(spans[0].property_eases(), Some(eases));
    assert_eq!(spans[1].property_eases(), None);
}
