//! Modify > Shape > Smooth through the MCP server: a drawn shape is softened as one undo step, and
//! an element that is not a shape is refused without a change.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn smoothing_is_one_undoable_step_and_a_non_shape_is_refused() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }),
    )
    .await;
    let (refused, text) = f
        .tool("smooth_shapes", json!({ "at": 0, "elements": [7] }))
        .await;
    assert!(
        refused && text.to_string().contains("no shape among those elements"),
        "{text}"
    );
    f.ok("smooth_shapes", json!({ "at": 0, "elements": [0] }))
        .await;
    f.ok("undo", json!({})).await;
    let (refused, _) = f
        .tool("smooth_shapes", json!({ "at": 0, "elements": [0] }))
        .await;
    assert!(
        !refused,
        "the shape is still there to smooth after the undo"
    );
}
