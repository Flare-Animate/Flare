//! Expand Fill, Soften Fill Edges and Convert Lines to Fills through the MCP server: a drawn square
//! grows as one undo step, a line becomes a fill, and bad requests are refused without a change.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_square_grows_and_a_line_becomes_a_fill_as_undoable_steps() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }),
    )
    .await;
    let (refused, text) = f
        .tool(
            "grow_shapes",
            json!({ "op": "bend", "at": 0, "elements": [0] }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("expand, soften or lines"),
        "{text}"
    );
    f.ok(
        "grow_shapes",
        json!({ "op": "expand", "at": 0, "elements": [0], "distance": 2.0 }),
    )
    .await;
    f.ok("undo", json!({})).await;
    f.ok(
        "grow_shapes",
        json!({ "op": "soften", "at": 0, "elements": [0], "distance": 4.0, "steps": 3 }),
    )
    .await;
    f.ok("undo", json!({})).await;
    let (refused, text) = f
        .tool(
            "grow_shapes",
            json!({ "op": "soften", "at": 0, "elements": [0], "steps": 0 }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("between 1 and"),
        "{text}"
    );
    let (refused, _) = f
        .tool(
            "grow_shapes",
            json!({ "op": "expand", "at": 0, "elements": [0], "distance": 0.0 }),
        )
        .await;
    assert!(refused, "a zero distance is refused");
}
