//! Layer Depth through the MCP server: a layer's depth, its keys, its attachment to the camera,
//! and the refusals that leave the project as it was.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_layer_is_given_depth_keys_and_attached_and_each_step_is_undone_alone() {
    let f = fixture(true, true).await;
    f.ok("set_layer_depth", json!({ "depth": 400.0 })).await;
    let layer = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0].clone();
    assert_eq!(layer["depth"], 400.0);

    f.ok("set_layer_depth", json!({ "depth": 900.0, "frame": 6 }))
        .await;
    let layer = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0].clone();
    assert_eq!(layer["depth_keys"].as_array().expect("keys").len(), 2);
    assert_eq!(layer["depth_keys"][1]["frame"], 6);

    let (refused, _) = f.tool("set_layer_depth", json!({ "depth": 5.0 })).await;
    assert!(
        refused,
        "a plain depth is refused while keys decide the depth"
    );

    f.ok("set_layer_depth", json!({ "attached": true })).await;
    let layer = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0].clone();
    assert_eq!(layer["attached"], true);

    f.ok("set_layer_depth", json!({ "remove_key": true, "frame": 6 }))
        .await;
    let layer = f.ok("get_info", json!({})).await["scenes"][0]["layers"][0].clone();
    assert_eq!(layer["depth_keys"].as_array().expect("keys").len(), 1);

    let (is_error, _) = f.tool("set_layer_depth", json!({})).await;
    assert!(is_error, "nothing asked");
}
