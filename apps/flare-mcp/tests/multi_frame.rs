//! Edit Multiple Frames through the MCP server: `transform_frames`.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture};
use serde_json::json;

async fn x_at(f: &Fixture, frame: u32) -> f64 {
    f.ok("evaluate_frame", json!({ "frame": frame })).await["placed"][0]["matrix"][4]
        .as_f64()
        .expect("x")
}

#[tokio::test]
async fn transform_frames_moves_the_range_as_one_step_and_refuses_nothing_to_do() {
    let f = fixture(true, false).await;
    let sym = f.ok("add_symbol", json!({ "name": "Ball" })).await["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    for (start, x) in [(0, 10.0), (4, 20.0), (8, 30.0)] {
        f.ok(
            "place_instance",
            json!({ "symbol": sym, "start": start, "duration": 4, "x": x }),
        )
        .await;
    }
    let before = f.revision().await;
    f.ok(
        "transform_frames",
        json!({ "from": 0, "to": 5, "dx": 100.0 }),
    )
    .await;
    assert_eq!(f.revision().await, before + 1, "one step");
    assert_eq!(x_at(&f, 0).await, 110.0);
    assert_eq!(x_at(&f, 4).await, 120.0);
    assert_eq!(x_at(&f, 8).await, 30.0, "outside the range");
    for bad in [
        json!({ "from": 40, "to": 50, "dx": 1.0 }),
        json!({ "from": 0, "to": 5 }),
        json!({ "from": 0, "to": 5, "scale_x": 0.0 }),
    ] {
        let (failed, _) = f.tool("transform_frames", bad.clone()).await;
        assert!(failed, "{bad}");
    }
    assert_eq!(f.revision().await, before + 1, "a refusal changes nothing");
}

#[tokio::test]
async fn transform_frames_with_a_layer_moves_that_layer_s_frames_only() {
    let f = fixture(true, false).await;
    let sym = f.ok("add_symbol", json!({ "name": "Ball" })).await["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 4, "x": 10.0, "y": 0.0 }),
    )
    .await;
    let other = f.ok("add_layer", json!({ "name": "B" })).await["layer"]
        .as_str()
        .expect("layer")
        .to_owned();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 4, "x": 50.0, "y": 100.0, "layer": other }),
    )
    .await;
    let before = f.revision().await;
    f.ok(
        "transform_frames",
        json!({ "from": 0, "to": 3, "layer": other, "dx": 100.0 }),
    )
    .await;
    let placed = f.ok("evaluate_frame", json!({ "frame": 0 })).await["placed"].clone();
    let x_at = |y: f64| {
        placed
            .as_array()
            .expect("placed")
            .iter()
            .find(|p| p["matrix"][5].as_f64() == Some(y))
            .and_then(|p| p["matrix"][4].as_f64())
            .expect("x")
    };
    assert_eq!(x_at(100.0), 150.0, "the layer's frames move");
    assert_eq!(x_at(0.0), 10.0, "the other layer stays");
    let (failed, _) = f
        .tool(
            "transform_frames",
            json!({ "from": 0, "to": 3, "layer": "not-a-layer", "dx": 1.0 }),
        )
        .await;
    assert!(failed, "a layer that is not one is refused");
    assert_eq!(f.revision().await, before + 1, "a refusal changes nothing");
}
