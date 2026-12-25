//! Combine Objects through the MCP server: a union of two drawn squares is one shape, as one undo
//! step, and a bad operation or a missing pair is refused without a change.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_union_is_one_undoable_step_and_bad_requests_are_refused() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }),
    )
    .await;
    f.ok(
        "draw_rect",
        json!({ "x": 5.0, "y": 0.0, "width": 10.0, "height": 10.0 }),
    )
    .await;
    let (refused, text) = f
        .tool(
            "combine_shapes",
            json!({ "op": "merge", "at": 0, "elements": [0, 1] }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("union, intersect, punch or crop"),
        "{text}"
    );
    let (refused, text) = f
        .tool(
            "combine_shapes",
            json!({ "op": "union", "at": 0, "elements": [0] }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("at least two"),
        "{text}"
    );
    f.ok(
        "combine_shapes",
        json!({ "op": "union", "at": 0, "elements": [0, 1] }),
    )
    .await;
    f.ok("undo", json!({})).await;
    let (refused, _) = f
        .tool(
            "combine_shapes",
            json!({ "op": "union", "at": 0, "elements": [0, 1] }),
        )
        .await;
    assert!(!refused, "the two shapes are back after the undo");
}
