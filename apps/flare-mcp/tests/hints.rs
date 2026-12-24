//! Shape hints through the MCP server: a shape tween from a square to one further right, hints
//! added, dragged onto the outlines (where they snap and place), removed, cleared and read, each an
//! undoable step, and the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

async fn shape_tween() -> common::Fixture {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0, "y": 0, "width": 10, "height": 10, "start": 0, "duration": 4 }),
    )
    .await;
    f.ok(
        "draw_rect",
        json!({ "x": 50, "y": 0, "width": 10, "height": 10, "start": 4, "duration": 1 }),
    )
    .await;
    f.ok(
        "frame_operation",
        json!({ "operation": "shape_tween", "at": 0 }),
    )
    .await;
    f
}

#[tokio::test]
async fn hints_are_added_dragged_read_and_removed_as_undoable_steps() {
    let f = shape_tween().await;
    f.ok("hint_add", json!({ "at": 0 })).await;
    let shown = f.ok("hint_show", json!({ "at": 0 })).await;
    assert_eq!(shown["side"], "start", "{shown}");
    assert_eq!(shown["hints"][0]["letter"], "a", "{shown}");
    assert_eq!(
        shown["hints"][0]["start_placed"], false,
        "a new hint is unplaced: {shown}"
    );
    // Dropped near the bottom edge of the start square, it snaps onto that edge and places.
    f.ok(
        "hint_move",
        json!({ "at": 0, "letter": "a", "side": "start", "x": 3.0, "y": -2.0 }),
    )
    .await;
    let moved = f.ok("hint_show", json!({ "at": 0 })).await;
    assert_eq!(moved["hints"][0]["start_placed"], true, "{moved}");
    assert_eq!(moved["hints"][0]["end_placed"], false, "{moved}");
    // The same hint read from the keyframe the tween ends on.
    f.ok("hint_add", json!({ "at": 4 })).await;
    let from_end = f.ok("hint_show", json!({ "at": 4 })).await;
    assert_eq!(from_end["side"], "end", "{from_end}");
    assert_eq!(
        from_end["hints"].as_array().map(Vec::len),
        Some(2),
        "{from_end}"
    );
    f.ok("hint_remove", json!({ "at": 0, "letter": "a" })).await;
    let after = f.ok("hint_show", json!({ "at": 0 })).await;
    assert_eq!(
        after["hints"][0]["letter"], "a",
        "the one left is a now: {after}"
    );
    assert_eq!(after["hints"].as_array().map(Vec::len), Some(1), "{after}");
    f.ok("hint_clear", json!({ "at": 0 })).await;
    assert!(
        f.ok("hint_show", json!({ "at": 0 })).await["hints"]
            .as_array()
            .expect("hints")
            .is_empty()
    );
    f.ok("undo", json!({})).await;
    assert_eq!(
        f.ok("hint_show", json!({ "at": 0 })).await["hints"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "one undo brings the cleared hint back"
    );
}

#[tokio::test]
async fn a_bad_hint_edit_is_refused_and_needs_write_access() {
    let f = shape_tween().await;
    let (refused, text) = f.tool("hint_add", json!({ "at": 5 })).await;
    assert!(
        refused && text.to_string().contains("shape tween"),
        "{text}"
    );
    let (refused, text) = f
        .tool("hint_remove", json!({ "at": 0, "letter": "b" }))
        .await;
    assert!(
        refused && text.to_string().contains("no shape hint"),
        "{text}"
    );
    let (refused, text) = f
        .tool(
            "hint_move",
            json!({ "at": 0, "letter": "a", "side": "middle", "x": 0.0, "y": 0.0 }),
        )
        .await;
    assert!(refused && text.to_string().contains("side"), "{text}");
    let (refused, text) = f
        .tool("hint_remove", json!({ "at": 0, "letter": "1" }))
        .await;
    assert!(refused && text.to_string().contains("a to z"), "{text}");
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only.tool("hint_add", json!({ "at": 0 })).await;
    assert!(refused, "a hint edit needs write access");
}
