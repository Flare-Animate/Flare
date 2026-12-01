//! An instance's color effect goes out in XFL as Animate writes it and comes back the same.
#![allow(clippy::expect_used)]

use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, SymbolId, Transform2D,
};
use flare_document::{
    ColorEffect, ColorTransform, Content, Document, FrameSpan, Instance, Layer, Scene, Symbol,
    Timeline,
};
use flare_export::{export_xfl, fla_bytes};
use flare_import::import_fla_bytes;
use std::num::NonZeroU32;

fn effects() -> Vec<ColorEffect> {
    vec![
        ColorEffect::None,
        ColorEffect::Brightness(-0.25),
        ColorEffect::Tint {
            color: Rgba8::opaque(255, 128, 0),
            amount: 0.5,
        },
        ColorEffect::Alpha(0.75),
        ColorEffect::Advanced(ColorTransform {
            multiply: [0.5, 1.0, -0.25, 1.0],
            add: [10.0, 0.0, -20.0, 0.0],
        }),
    ]
}

fn document() -> Document {
    let symbol = Symbol::new(SymbolId::new(), "Ball", Timeline::default());
    let spans = effects()
        .into_iter()
        .enumerate()
        .map(|(start, effect)| {
            let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
                .with_color_effect(effect)
                .expect("valid");
            let start = u32::try_from(start).expect("small");
            FrameSpan::new(start, NonZeroU32::MIN, Content::Instance(instance))
        })
        .collect();
    let layer = Layer::new(LayerId::new(), "L", spans).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![symbol],
    )
    .expect("document")
}

fn effects_of(document: &Document) -> Vec<ColorEffect> {
    document.scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .map(|span| match span.content() {
            Content::Instance(instance) => instance.color_effect(),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn each_style_is_written_with_animates_attributes() {
    let output = export_xfl(&document()).expect("export");
    let main = &output
        .files
        .iter()
        .find(|(name, _)| name.ends_with("DOMDocument.xml"))
        .expect("main")
        .1;
    for wanted in [
        r#"<Color brightness="-0.25"/>"#,
        r##"<Color tintMultiplier="0.5" tintColor="#FF8000"/>"##,
        r#"<Color alphaMultiplier="0.75"/>"#,
        r#"redMultiplier="0.5""#,
        r#"blueOffset="-20""#,
    ] {
        assert!(main.contains(wanted), "{wanted} in {main}");
    }
    assert_eq!(main.matches("<color>").count(), 4, "none writes nothing");
}

#[test]
fn every_style_comes_back_from_an_exported_fla() {
    let output = export_xfl(&document()).expect("export");
    let back = import_fla_bytes(fla_bytes(&output).expect("bytes")).expect("import");
    assert_eq!(effects_of(&back.document), effects());
    assert!(
        !back.diagnostics.iter().any(|d| d.message.contains("color")),
        "{:?}",
        back.diagnostics
    );
}
