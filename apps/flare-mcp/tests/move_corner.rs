//! The `move_corner` tool through the MCP server: the wiring of `flare_tools::reshape`, joined
//! lines moving together, a dry run that needs no write access, one undo step, and the refusals
//! that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

async fn two_joined_lines(f: &common::Fixture, object_drawing: bool) {
    for points in [
        [[100.0, 0.0], [100.0, 100.0]],
        [[100.0, 100.0], [150.0, 150.0]],
    ] {
        f.ok(
            "draw_line",
            json!({ "points": points, "object_drawing": object_drawing }),
        )
        .await;
    }
}

#[tokio::test]
async fn moving_where_two_merged_lines_meet_moves_both_as_one_step() {
    let f = fixture(true, false).await;
    two_joined_lines(&f, false).await;
    let there =
        json!({ "from": [130.0, 90.0], "to": [0.0, 0.0], "tolerance": 2.0, "dry_run": true });
    let (refused, _) = f.tool("move_corner", there.clone()).await;
    assert!(refused, "nothing is there yet");
    let plan = f
        .ok(
            "move_corner",
            json!({ "from": [101.0, 101.0], "to": [130.0, 90.0], "dry_run": true }),
        )
        .await;
    assert_eq!(plan["moved"], false);
    assert_eq!(
        plan["corner"]["joined"].as_array().map(Vec::len),
        Some(2),
        "{plan}"
    );
    let moved = f
        .ok(
            "move_corner",
            json!({ "from": [101.0, 101.0], "to": [130.0, 90.0] }),
        )
        .await;
    assert_eq!(moved["moved"], true);
    let after = f.ok("move_corner", there.clone()).await;
    assert_eq!(
        after["corner"]["joined"].as_array().map(Vec::len),
        Some(2),
        "both ends moved: {after}"
    );
    f.ok("undo", json!({})).await;
    let (refused, _) = f.tool("move_corner", there).await;
    assert!(refused, "one undo step puts the corner back");
}

#[tokio::test]
async fn objects_a_miss_and_no_write_access_are_refused() {
    let f = fixture(true, false).await;
    two_joined_lines(&f, true).await;
    let (refused, text) = f
        .tool(
            "move_corner",
            json!({ "from": [100.0, 100.0], "to": [0.0, 0.0] }),
        )
        .await;
    assert!(
        refused && text.to_string().contains("no merged line or shape"),
        "{text}"
    );
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only
        .tool(
            "move_corner",
            json!({ "from": [0.0, 0.0], "to": [1.0, 1.0] }),
        )
        .await;
    assert!(refused, "a move needs write access");
    let (refused, _) = read_only
        .tool(
            "move_corner",
            json!({ "from": [0.0, 0.0], "to": [1.0, 1.0], "layer": "nope", "dry_run": true }),
        )
        .await;
    assert!(refused, "a bad layer id");
}
