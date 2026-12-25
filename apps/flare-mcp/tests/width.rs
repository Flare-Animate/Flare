//! The width tools through the MCP server: a profile set, points added, moved and removed as
//! undoable steps, `width_show` reading them, and the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_profile_and_points_are_set_read_and_removed_as_undoable_steps() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    f.ok(
        "width_set_profile",
        json!({ "at": 0, "preset": "taper_both" }),
    )
    .await;
    let shown = f.ok("width_show", json!({ "at": 0 })).await;
    assert_eq!(shown["profile"], "taper_both", "{shown}");
    f.ok("width_set_profile", json!({ "at": 0, "preset": "uniform" }))
        .await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "uniform"
    );
    f.ok("undo", json!({})).await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "taper_both",
        "one undo brings it back"
    );
    // The taper's points are at 0, 0.5 and 1. A point at 0.25 goes between the first two.
    let added = f
        .ok(
            "width_add_point",
            json!({ "at": 0, "t": 0.25, "left": 3.0, "right": 3.0 }),
        )
        .await;
    assert_eq!(added["index"], 1, "{added}");
    f.ok("width_move_point", json!({ "at": 0, "index": 1, "t": 0.3 }))
        .await;
    let shown = f.ok("width_show", json!({ "at": 0 })).await;
    assert_eq!(shown["profile"], "custom");
    assert_eq!(
        shown["points"][1]["left"].as_f64(),
        Some(3.0),
        "a value left out stays: {shown}"
    );
    assert!((shown["points"][1]["t"].as_f64().expect("t") - 0.3).abs() < 1e-5);
    f.ok("width_remove_point", json!({ "at": 0, "index": 1 }))
        .await;
    assert_eq!(
        f.ok("width_show", json!({ "at": 0 })).await["profile"],
        "taper_both",
        "back to the preset"
    );
}

#[tokio::test]
async fn a_bad_width_edit_is_refused_and_needs_write_access() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_line",
        json!({ "points": [[0.0, 0.0], [100.0, 0.0]], "width": 8.0 }),
    )
    .await;
    let (refused, text) = f
        .tool("width_set_profile", json!({ "at": 0, "preset": "wobbly" }))
        .await;
    assert!(
        refused && text.to_string().contains("no profile named"),
        "{text}"
    );
    let (refused, text) = f
        .tool("width_add_point", json!({ "at": 0, "t": 1.5 }))
        .await;
    assert!(
        refused && text.to_string().contains("between 0 and 1"),
        "{text}"
    );
    let (refused, text) = f
        .tool("width_move_point", json!({ "at": 0, "index": 4, "t": 0.5 }))
        .await;
    assert!(
        refused && text.to_string().contains("no width point 4"),
        "{text}"
    );
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only
        .tool("width_set_profile", json!({ "at": 0, "preset": "bulge" }))
        .await;
    assert!(refused, "a width edit needs write access");
}
