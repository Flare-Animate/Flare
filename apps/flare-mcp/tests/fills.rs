//! `set_fill_gradient` and `set_fill_bitmap` through the MCP server: the wiring of
//! `flare_tools::paint::set_fill`, one undo step, the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use std::num::NonZeroU32;

use common::fixture_of;
use flare_core::{BitmapId, DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Bitmap, Content, Document, FrameSpan, Layer, Scene, Shape, Timeline};
use serde_json::json;

/// A frame holding a red square, and a 4x4 picture in the library for fills to use.
fn document() -> (Document, BitmapId) {
    let square = Shape::rect(
        ShapeId::new(),
        0.0,
        0.0,
        30.0,
        30.0,
        Rgba8::opaque(255, 0, 0),
    )
    .expect("rect");
    let span = FrameSpan::new(0, NonZeroU32::new(1).expect("nz"), Content::Shape(square));
    let layer = Layer::new(LayerId::new(), "L", vec![span]).expect("layer");
    let picture = Bitmap::new(BitmapId::new(), "tile", 4, 4, vec![255; 64]).expect("bitmap");
    let id = picture.id();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(vec![picture])
    .expect("bitmaps");
    (document, id)
}

fn radial_stops() -> serde_json::Value {
    json!([
        { "offset": 0.0, "color": "ff0000" },
        { "offset": 0.5, "color": "#00ff00" },
        { "offset": 1.0, "color": "0000ff80" }
    ])
}

#[tokio::test]
async fn a_radial_gradient_is_set_once_and_says_so_when_repeated() {
    let (document, _) = document();
    let f = fixture_of(&document, true, false, vec![]).await;
    let before = f.revision().await;
    let set = f
        .ok(
            "set_fill_gradient",
            json!({
                "at": 0, "kind": "radial", "from": [15.0, 15.0], "to": [30.0, 15.0],
                "stops": radial_stops(), "spread": "reflect"
            }),
        )
        .await;
    assert!(set.get("unchanged").is_none(), "{set}");
    assert_eq!(f.revision().await, before + 1, "one undo step");
    let again = f
        .ok(
            "set_fill_gradient",
            json!({
                "at": 0, "kind": "radial", "from": [15.0, 15.0], "to": [30.0, 15.0],
                "stops": radial_stops(), "spread": "reflect"
            }),
        )
        .await;
    assert_eq!(again["unchanged"], true);
    assert_eq!(f.revision().await, before + 1, "the same fill is no change");
}

#[tokio::test]
async fn a_bitmap_fill_uses_the_library_picture_and_is_one_undo_step() {
    let (document, id) = document();
    let f = fixture_of(&document, true, false, vec![]).await;
    let before = f.revision().await;
    f.ok(
        "set_fill_bitmap",
        json!({ "at": 0, "bitmap": id.as_uuid().to_string(), "tiled": true, "matrix": [2.0, 0.0, 0.0, 2.0, 0.0, 0.0] }),
    )
    .await;
    assert_eq!(f.revision().await, before + 1);
}

#[tokio::test]
async fn refusals_name_the_fault_and_change_nothing() {
    let (document, id) = document();
    let f = fixture_of(&document, true, false, vec![]).await;
    let before = f.revision().await;
    let cases = [
        // One stop is not a gradient.
        json!({ "at": 0, "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": [{ "offset": 0.0, "color": "000000" }] }),
        // Stops out of order.
        json!({ "at": 0, "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": [{ "offset": 0.8, "color": "000000" }, { "offset": 0.1, "color": "ffffff" }] }),
        // A stop past the end.
        json!({ "at": 0, "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": [{ "offset": 1.5, "color": "000000" }, { "offset": 1.0, "color": "ffffff" }] }),
        // Two points on one place.
        json!({ "at": 0, "kind": "radial", "from": [1.0, 1.0], "to": [1.0, 1.0], "stops": [{ "offset": 0.0, "color": "000000" }, { "offset": 1.0, "color": "ffffff" }] }),
        // A colour that is not one.
        json!({ "at": 0, "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": [{ "offset": 0.0, "color": "red" }, { "offset": 1.0, "color": "ffffff" }] }),
        // A kind that is not one.
        json!({ "at": 0, "kind": "conic", "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": radial_stops() }),
        // Sixteen stops is more than the fifteen a gradient takes.
        json!({ "at": 0, "from": [0.0, 0.0], "to": [5.0, 0.0], "stops": (0..16).map(|i| json!({ "offset": i as f64 / 15.0, "color": "000000" })).collect::<Vec<_>>() }),
    ];
    for case in cases {
        let (bad, message) = f.tool("set_fill_gradient", case.clone()).await;
        assert!(bad, "refused: {case}");
        assert!(!message.to_string().is_empty(), "{case}");
    }
    let (bad, message) = f
        .tool(
            "set_fill_bitmap",
            json!({ "at": 0, "bitmap": "00000000-0000-4000-8000-000000000000" }),
        )
        .await;
    assert!(bad, "a picture not in the project is refused");
    assert!(message.to_string().contains("no bitmap"), "{message}");
    let (bad, _) = f
        .tool(
            "set_fill_bitmap",
            json!({ "at": 0, "bitmap": id.as_uuid().to_string(), "matrix": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }),
        )
        .await;
    assert!(bad, "a matrix that flattens the picture is refused");
    assert_eq!(f.revision().await, before, "nothing changed");
}

#[tokio::test]
async fn an_angle_is_one_step_and_a_radial_one_or_a_mix_is_refused() {
    let (document, _) = document();
    let f = fixture_of(&document, true, false, vec![]).await;
    let before = f.revision().await;
    let stops = json!([{ "offset": 0.0, "color": "ff0000" }, { "offset": 1.0, "color": "0000ff" }]);
    f.ok(
        "set_fill_gradient",
        json!({ "at": 0, "angle": 30.0, "stops": stops }),
    )
    .await;
    assert_eq!(f.revision().await, before + 1);
    for args in [
        json!({ "at": 0, "kind": "radial", "angle": 30.0, "stops": stops }),
        json!({ "at": 0, "angle": 30.0, "from": [0.0, 0.0], "to": [1.0, 1.0], "stops": stops }),
        json!({ "at": 0, "angle": 30.0, "length": 0.0, "stops": stops }),
        json!({ "at": 0, "stops": stops }),
    ] {
        let (bad, text) = f.tool("set_fill_gradient", args.clone()).await;
        assert!(bad, "{args}: {text}");
    }
    assert_eq!(f.revision().await, before + 1);
}
