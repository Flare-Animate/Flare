//! A drawing tool's gradient or library-picture fill through the MCP server: the wiring of
//! `flare_tools::paint::painted_shape`, with the refusals that change nothing.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn draw_rect_takes_a_gradient_at_an_angle_as_one_drawn_shape() {
    let f = fixture(true, false).await;
    let drawn = f
        .ok(
            "draw_rect",
            json!({
                "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0, "merge": true,
                "fill_gradient": 90.0, "stops": ["0:#ff0000", "1:#0000ff"]
            }),
        )
        .await;
    assert_eq!(
        drawn["elements"].as_array().map(Vec::len),
        Some(1),
        "the fill, with no outline"
    );
    let polygon = f
        .ok(
            "draw_polygon",
            json!({
                "points": [[0.0, 0.0], [30.0, 0.0], [15.0, 20.0]],
                "fill_gradient": 0.0, "gradient_length": 50.0,
                "stops": ["0:#000000", "1:#ffffff"]
            }),
        )
        .await;
    assert!(polygon["element"].is_number(), "the polygon is drawn");
}

#[tokio::test]
async fn a_gradient_without_stops_a_missing_picture_or_an_orphan_option_draws_nothing() {
    let f = fixture(true, false).await;
    let before = f.ok("get_info", json!({})).await;
    for args in [
        json!({ "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0, "fill_gradient": 0.0 }),
        json!({
            "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0,
            "fill_picture": "00000000-0000-0000-0000-000000000001"
        }),
        json!({ "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0, "tiled": true }),
        json!({
            "x": 0.0, "y": 0.0, "width": 40.0, "height": 40.0,
            "fill_gradient": 0.0, "stops": ["not a stop"]
        }),
    ] {
        let (refused, _) = f.tool("draw_rect", args.clone()).await;
        assert!(refused, "{args} is refused");
    }
    assert_eq!(f.ok("get_info", json!({})).await, before, "nothing changed");
}
