//! The `freeze_effects` and `unfreeze_effects` tools through the MCP server: the wiring of
//! `flare_runtime::freeze_effects`, one undo step each, and a refusal that changes nothing.
#![allow(clippy::expect_used)]

mod common;

use std::num::NonZeroU32;

use common::fixture_of;
use flare_core::{DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Stage, Timeline};
use serde_json::json;

/// A 100 by 60 stage with a red 30 by 20 rectangle at (10, 10) on frames 0 to 4.
fn document() -> Document {
    let rect = Shape::rect(
        ShapeId::new(),
        10.0,
        10.0,
        30.0,
        20.0,
        Rgba8::opaque(255, 0, 0),
    )
    .expect("rect");
    let span = FrameSpan::new(0, NonZeroU32::new(5).expect("5"), Content::Shape(rect));
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![span]).expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_stage(Stage::new(100, 60, Rgba8::WHITE).expect("stage"))
}

#[tokio::test]
async fn a_layer_with_effects_is_frozen_listed_and_unfrozen_one_step_each() {
    let f = fixture_of(&document(), true, false, vec![]).await;
    let rev = f.revision().await;
    let (failed, said) = f.tool("freeze_effects", json!({ "frame": 2 })).await;
    assert!(failed, "no effects, nothing to freeze: {said}");
    assert!(said.to_string().contains("nothing to freeze"), "{said}");
    assert_eq!(f.revision().await, rev, "a refusal changes nothing");

    f.ok("add_effect", json!({ "kind": "drop-shadow" })).await;
    let before = f.revision().await;
    f.ok("freeze_effects", json!({ "frame": 2 })).await;
    assert_eq!(f.revision().await, before + 1, "one step");
    let layers = f.ok("get_info", json!({})).await["scenes"][0]["layers"].clone();
    assert_eq!(layers[0]["frozen"], json!([0]));

    f.ok("unfreeze_effects", json!({ "frame": 0, "to": 4 }))
        .await;
    let layers = f.ok("get_info", json!({})).await["scenes"][0]["layers"].clone();
    assert_eq!(layers[0]["frozen"], json!([]));
    f.ok("undo", json!({})).await;
    let layers = f.ok("get_info", json!({})).await["scenes"][0]["layers"].clone();
    assert_eq!(layers[0]["frozen"], json!([0]), "undo freezes it again");
}
