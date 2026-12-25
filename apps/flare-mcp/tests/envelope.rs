//! Modify > Transform > Envelope and Distort through the MCP server: a handle bends a drawn shape
//! as one undo step, and an element that is not a shape, or a handle past its range, is refused
//! without a change.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn an_envelope_handle_is_one_undoable_step_and_a_non_shape_is_refused() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 60.0 }),
    )
    .await;
    let (refused, text) = f
        .tool(
            "envelope_bend",
            json!({ "at": 0, "elements": [7], "index": 15, "x": 120.0, "y": 80.0 }),
        )
        .await;
    assert!(refused && text.to_string().contains("Envelope"), "{text}");
    let (refused, text) = f
        .tool(
            "envelope_bend",
            json!({ "at": 0, "elements": [0], "index": 16, "x": 1.0, "y": 1.0 }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("no handle 16"),
        "{text}"
    );
    f.ok(
        "envelope_bend",
        json!({ "at": 0, "elements": [0], "index": 15, "x": 120.0, "y": 80.0 }),
    )
    .await;
    f.ok("undo", json!({})).await;
    let (refused, _) = f
        .tool(
            "envelope_bend",
            json!({ "at": 0, "elements": [0], "index": 15, "x": 120.0, "y": 80.0 }),
        )
        .await;
    assert!(!refused, "the shape is still there to bend after the undo");
}

#[tokio::test]
async fn a_distortion_corner_reshapes_the_frame_and_a_handle_past_its_range_is_refused() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 60.0 }),
    )
    .await;
    let (refused, text) = f
        .tool(
            "distort_bend",
            json!({ "at": 0, "elements": [0], "corner": 8, "x": 1.0, "y": 1.0 }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("no handle 8"),
        "{text}"
    );
    let out = f
        .ok(
            "distort_bend",
            json!({ "at": 0, "elements": [0], "corner": 2, "x": 140.0, "y": 90.0 }),
        )
        .await;
    assert_eq!(out["exact"], true, "{out}");
}
