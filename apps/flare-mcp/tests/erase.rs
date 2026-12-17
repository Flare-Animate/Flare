//! The `erase` tool through the MCP server: wiring of `flare_tools::eraser::plan`, one undo
//! step, and the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

async fn shapes(f: &common::Fixture) -> u64 {
    let info = f.ok("get_info", json!({})).await;
    info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .filter_map(|l| l["elements"].as_u64())
        .sum()
}

#[tokio::test]
async fn erase_cuts_and_faucet_deletes_as_undoable_steps() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "merge": true, "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0 }),
    )
    .await;
    let cut = f
        .ok(
            "erase",
            json!({ "points": [[20.0, 20.0]], "shape": "square", "size": 10.0 }),
        )
        .await;
    assert_eq!(cut["erased"], true);
    f.ok("undo", json!({})).await;
    f.ok("erase", json!({ "points": [[20.0, 20.0]], "faucet": true }))
        .await;
    assert_eq!(shapes(&f).await, 0, "faucet took the shape whole");
}

#[tokio::test]
async fn nothing_erased_a_wrong_request_or_no_write_access_is_refused() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "merge": true, "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0 }),
    )
    .await;
    for (args, says) in [
        (json!({ "points": [[400.0, 400.0]] }), "nothing is erased"),
        (
            json!({ "points": [[0.0, 0.0]], "mode": "sparkles" }),
            "no mode",
        ),
        (
            json!({ "points": [[0.0, 0.0]], "shape": "star" }),
            "no shape",
        ),
        (
            json!({ "points": [[0.0, 0.0]], "mode": "selected-fills" }),
            "selected",
        ),
        (json!({ "points": [[0.0, 0.0]], "layer": "nope" }), "layer"),
    ] {
        let (refused, text) = f.tool("erase", args.clone()).await;
        assert!(refused && text.to_string().contains(says), "{args}: {text}");
    }
    assert_eq!(shapes(&f).await, 1, "nothing changed");
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only
        .tool("erase", json!({ "points": [[0.0, 0.0]] }))
        .await;
    assert!(refused);
}
