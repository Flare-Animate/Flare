use super::*;
use crate::codec::from_cbor;
use flare_document::{ColorEffect, ColorTransform};

fn with_effects(effects: &[ColorEffect]) -> Document {
    let symbol = Symbol::new(SymbolId::new(), "Ball", Timeline::default());
    let spans = effects
        .iter()
        .enumerate()
        .map(|(index, effect)| {
            let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
                .with_color_effect(*effect)
                .expect("valid");
            let start = u32::try_from(index).expect("small");
            FrameSpan::new(start, NonZeroU32::MIN, Content::Instance(instance))
                .with_tween(Tween::Linear)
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

#[test]
fn every_style_of_color_effect_survives_saving_and_opening() {
    let effects = [
        ColorEffect::None,
        ColorEffect::Brightness(-0.35),
        ColorEffect::Tint {
            color: Rgba8::opaque(12, 200, 99),
            amount: 0.7,
        },
        ColorEffect::Alpha(0.125),
        ColorEffect::Advanced(ColorTransform {
            multiply: [0.5, -1.0, 1.0, 0.75],
            add: [10.0, -255.0, 0.0, 3.5],
        }),
    ];
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("colors.flare");
    let document = with_effects(&effects);
    save(&document, &path).expect("save");
    assert_eq!(load(&path).expect("load"), document);
}

#[test]
fn an_effect_out_of_range_is_a_damaged_file() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("bad.flare");
    save(&with_effects(&[ColorEffect::Alpha(0.5)]), &path).expect("save");
    edit_values(&path, &["scene"], |v| {
        set_key(v, "amount", &serde_json::json!(3.0));
    });
    let error = load(&path).expect_err("refused");
    assert!(matches!(error, StorageError::Corrupt(_)), "{error}");
}

#[test]
fn an_instance_with_no_effect_writes_none_so_older_files_and_newer_ones_agree() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("plain.flare");
    save(&with_effects(&[ColorEffect::None]), &path).expect("save");
    let text: String = records::rows(&path)
        .into_iter()
        .filter(|row| row.kind == "scene")
        .map(|row| {
            let value: serde_json::Value = from_cbor(&row.record).expect("cbor");
            value.to_string()
        })
        .collect();
    assert!(text.contains("\"first_frame\""), "the instance is in it");
    let seen = text.contains("\"color\"");
    assert!(!seen, "no color key for an instance without one");
}
