//! The HTML5 page draws an instance's color effect: each tween step's shape in its own color.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::Transform2D;
use flare_core::{DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId};
use flare_document::{
    ColorEffect, Content, Document, FrameSpan, Instance, Layer, Scene, Shape, Symbol, Timeline,
    Tween,
};
use flare_publish::{Html5Options, publish_html5};
use serde_json::{Value, json};

fn data(html: &str) -> Value {
    let open = "<script id=\"flare-data\" type=\"application/json\">";
    let start = html.find(open).expect("data element") + open.len();
    let end = start + html[start..].find("</script>").expect("closed");
    serde_json::from_str(&html[start..end]).expect("the data is JSON")
}

#[test]
fn a_tweened_tint_writes_a_shape_in_each_color_and_one_per_frame() {
    let square = Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, Rgba8::WHITE).expect("rect");
    let inner = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(square))],
    )
    .expect("layer");
    let symbol = Symbol::new(SymbolId::new(), "Ball", Timeline::new(vec![inner]));
    let keyed = |start: u32, duration: u32, amount: f32| {
        let tint = ColorEffect::Tint {
            color: Rgba8::opaque(0, 0, 0),
            amount,
        };
        let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
            .with_color_effect(tint)
            .expect("valid");
        FrameSpan::new(
            start,
            NonZeroU32::new(duration).expect("nonzero"),
            Content::Instance(instance),
        )
    };
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![keyed(0, 2, 0.0).with_tween(Tween::Linear), keyed(2, 1, 1.0)],
    )
    .expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(12, 1).expect("rate"),
        vec![scene],
        vec![symbol],
    )
    .expect("document");
    let published = publish_html5(&document, &Html5Options::default()).expect("publish");
    let d = data(&published.html);
    let fills: Vec<Value> = d["shapes"]
        .as_array()
        .expect("shapes")
        .iter()
        .map(|s| s["fill"].clone())
        .collect();
    assert_eq!(
        fills,
        vec![
            json!([255, 255, 255, 255]),
            json!([128, 128, 128, 255]),
            json!([0, 0, 0, 255]),
        ]
    );
}
