//! Create Motion Tween, and the shape tween and its removal, on a keyframe through the MCP server.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_drawing_is_made_a_symbol_and_tweened_over_a_second() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "start": 0, "duration": 1 }),
    )
    .await;
    let before = f.revision().await;
    let made = f
        .ok(
            "frame_operation",
            json!({ "operation": "motion_tween", "at": 0 }),
        )
        .await;
    assert!(made["symbol"].is_string(), "{made}");
    assert_eq!(made["frames"], 24);
    assert_eq!(f.revision().await, before + 1, "one undo step");
    let late = f.ok("evaluate_frame", json!({ "frame": 20 })).await;
    assert_eq!(late["placed"].as_array().expect("placed").len(), 1);
    f.ok(
        "frame_operation",
        json!({ "operation": "remove_tween", "at": 5 }),
    )
    .await;
    let (is_error, message) = f
        .tool(
            "frame_operation",
            json!({ "operation": "shape_tween", "at": 0 }),
        )
        .await;
    assert!(
        is_error && message.to_string().contains("shape tween"),
        "{message}"
    );
}

#[tokio::test]
async fn two_drawings_in_one_keyframe_are_refused_with_the_reason() {
    let f = fixture(true, false).await;
    for x in [0, 20] {
        f.ok(
            "draw_rect",
            json!({ "x": x, "y": 0, "width": 10, "height": 10, "start": 0, "duration": 4 }),
        )
        .await;
    }
    let before = f.revision().await;
    let (is_error, message) = f
        .tool(
            "frame_operation",
            json!({ "operation": "motion_tween", "at": 0 }),
        )
        .await;
    assert!(
        is_error && message.to_string().contains("moves one"),
        "{message}"
    );
    assert_eq!(f.revision().await, before, "nothing changed");
}
