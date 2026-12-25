//! The `movie_outline` tool through the MCP server: the outline of a drawn rectangle, read-only.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn the_outline_names_the_shape_in_its_keyframe_and_changes_nothing() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }),
    )
    .await;
    let revision = f.ok("get_info", json!({})).await["revision"].clone();
    let tree = f.ok("movie_outline", json!({})).await;
    let key = &tree["scenes"][0]["layers"][0]["keyframes"][0];
    assert_eq!(key["start"], 0);
    assert_eq!(key["elements"][0]["kind"], "shape");
    assert_eq!(
        f.ok("get_info", json!({})).await["revision"],
        revision,
        "a read changes nothing"
    );
    let read_only = fixture(false, false).await;
    let (refused, _) = read_only.tool("movie_outline", json!({})).await;
    assert!(!refused, "reading the outline needs no write access");
}
