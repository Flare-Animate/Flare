//! Marking keyframes with a color through the MCP server.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture};
use serde_json::{Value, json};

async fn marks(f: &Fixture) -> Value {
    f.ok("get_info", json!({})).await["scenes"][0]["layers"][0]["marks"].clone()
}

#[tokio::test]
async fn a_keyframe_is_marked_reported_by_get_info_and_unmarked_each_one_undo_step() {
    let f = fixture(true, false).await;
    for (x, start, duration) in [(0, 0, 5), (10, 5, 3)] {
        f.ok(
            "draw_rect",
            json!({ "x": x, "y": 0, "width": 5, "height": 5, "start": start, "duration": duration }),
        )
        .await;
    }
    assert_eq!(marks(&f).await, json!([]));
    let before = f.revision().await;
    f.ok(
        "frame_operation",
        json!({ "operation": "mark_keyframe", "at": 6, "mark": "purple" }),
    )
    .await;
    assert_eq!(marks(&f).await, json!([{ "frame": 5, "mark": "purple" }]));
    assert_eq!(f.revision().await, before + 1);
    f.ok(
        "frame_operation",
        json!({ "operation": "mark_keyframe", "at": 0, "to": 7, "mark": "none" }),
    )
    .await;
    assert_eq!(marks(&f).await, json!([]));
    f.ok("undo", json!({})).await;
    assert_eq!(marks(&f).await, json!([{ "frame": 5, "mark": "purple" }]));
}

#[tokio::test]
async fn a_mark_that_is_not_one_or_frames_with_no_keyframe_are_refused_and_change_nothing() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0, "y": 0, "width": 5, "height": 5, "start": 0, "duration": 4 }),
    )
    .await;
    let before = f.revision().await;
    for (args, says) in [
        (
            json!({ "operation": "mark_keyframe", "at": 0, "mark": "teal-ish" }),
            "not a keyframe mark",
        ),
        (
            json!({ "operation": "mark_keyframe", "at": 0 }),
            "needs `mark`",
        ),
        (
            json!({ "operation": "mark_keyframe", "at": 50, "mark": "red" }),
            "no keyframe",
        ),
    ] {
        let (is_error, message) = f.tool("frame_operation", args.clone()).await;
        assert!(
            is_error && message.to_string().contains(says),
            "{args}: {message}"
        );
    }
    assert_eq!(f.revision().await, before, "a refusal changes nothing");
}
