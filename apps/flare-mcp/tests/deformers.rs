//! Deformers through the MCP server: put on, posed, tweened, read back and taken off.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_grid_is_posed_on_the_end_keyframe_and_read_back_and_a_bend_goes_on_a_keyframe() {
    let f = fixture(true, false).await;
    let sym = f
        .ok(
            "add_symbol",
            json!({ "name": "Arm", "width": 40.0, "height": 10.0, "color": "ff0000" }),
        )
        .await["symbol"]
        .as_str()
        .expect("id")
        .to_string();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 4, "tween": true }),
    )
    .await;
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 4, "duration": 1 }),
    )
    .await;
    let before = f.revision().await;
    let grid = f
        .ok(
            "deform",
            json!({ "at": 4, "action": "grid", "columns": 3, "rows": 2 }),
        )
        .await;
    assert_eq!(grid["deformer"]["kind"], "grid");
    assert_eq!(f.revision().await, before + 1, "one undo step");
    let moved = f
        .ok(
            "deform",
            json!({ "at": 4, "action": "move", "point": 5, "to": [60.0, 30.0] }),
        )
        .await;
    assert_eq!(moved["deformer"]["points"][5], json!([60.0, 30.0]));
    let read = f.ok("get_deformer", json!({ "at": 4 })).await;
    assert_eq!(read["deformer"], moved["deformer"]);
    // Nothing on the first keyframe: the tween bends in from straight.
    let first = f.ok("get_deformer", json!({ "at": 0 })).await;
    assert!(first["deformer"].is_null());
    let bend = f
        .ok(
            "deform",
            json!({ "at": 0, "on": "keyframe", "action": "bend", "points": 3 }),
        )
        .await;
    assert_eq!(bend["deformer"]["kind"], "bend");
    let removed = f.ok("deform", json!({ "at": 4, "action": "remove" })).await;
    assert!(removed["deformer"].is_null());
    let (error, refused) = f
        .tool("deform", json!({ "at": 4, "action": "twist" }))
        .await;
    assert!(
        error && refused.to_string().contains("grid, bend, move or remove"),
        "{refused}"
    );
    let (error, missing) = f
        .tool("deform", json!({ "at": 4, "action": "move", "point": 1 }))
        .await;
    assert!(
        error && missing.to_string().contains("`point` and `to`"),
        "{missing}"
    );
}

#[tokio::test]
async fn a_layer_is_made_to_follow_another_in_one_step_and_a_loop_is_refused() {
    let f = fixture(true, false).await;
    let sym = f
        .ok(
            "add_symbol",
            json!({ "name": "Arm", "width": 40.0, "height": 10.0, "color": "ff0000" }),
        )
        .await["symbol"]
        .as_str()
        .expect("id")
        .to_string();
    f.ok(
        "place_instance",
        json!({ "symbol": sym, "start": 0, "duration": 4 }),
    )
    .await;
    let hand = f.ok("add_layer", json!({ "name": "Hand" })).await["layer"]
        .as_str()
        .expect("id")
        .to_string();
    let info = f.ok("get_info", json!({})).await;
    let arm = info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .filter_map(|l| l["id"].as_str())
        .find(|id| *id != hand)
        .expect("arm")
        .to_string();
    let before = f.revision().await;
    f.ok("set_layer_parent", json!({ "layer": hand, "parent": arm }))
        .await;
    assert_eq!(f.revision().await, before + 1, "one undo step");
    let info = f.ok("get_info", json!({})).await;
    let follows: Vec<_> = info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|l| l["follows"].clone())
        .collect();
    assert!(follows.contains(&json!(arm)), "{follows:?}");
    let (refused, _) = f
        .tool("set_layer_parent", json!({ "layer": arm, "parent": hand }))
        .await;
    assert!(refused, "a loop is refused");
    f.ok("set_layer_parent", json!({ "layer": hand })).await;
}
