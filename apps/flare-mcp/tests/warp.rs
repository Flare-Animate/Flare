//! The Asset Warp pin tools through the MCP server: place, drag and remove a pin on a drawn
//! rectangle as one undo step each, and the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_pin_is_placed_dragged_and_removed_as_undoable_steps() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }),
    )
    .await;
    f.ok("warp_add_pin", json!({ "at": 0, "point": [50.0, 50.0] }))
        .await;
    f.ok(
        "warp_move_pin",
        json!({ "at": 0, "pin": 0, "to": [60.0, 40.0] }),
    )
    .await;
    f.ok("warp_remove_pin", json!({ "at": 0, "pin": 0 })).await;
    // Each edit is one undo step: undoing the removal brings the pin back, so a second removal
    // of the same pin is accepted only after the undo puts it there.
    f.ok("undo", json!({})).await;
    f.ok("warp_remove_pin", json!({ "at": 0, "pin": 0 })).await;
}

#[tokio::test]
async fn a_pin_out_of_reach_or_missing_is_refused_and_needs_write_access() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }),
    )
    .await;
    let (refused, text) = f
        .tool("warp_add_pin", json!({ "at": 0, "point": [900.0, 900.0] }))
        .await;
    assert!(
        refused && text.to_string().contains("within one element's size"),
        "{text}"
    );
    let (refused, text) = f
        .tool(
            "warp_move_pin",
            json!({ "at": 0, "pin": 3, "to": [1.0, 1.0] }),
        )
        .await;
    assert!(refused && text.to_string().contains("no pin 3"), "{text}");
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only
        .tool("warp_add_pin", json!({ "at": 0, "point": [1.0, 1.0] }))
        .await;
    assert!(refused, "a pin needs write access");
}
