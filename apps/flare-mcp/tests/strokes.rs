//! `draw_line`, `get_stroke_modes` and `add_stick_figure`: the Line tool, the Pencil's modes and
//! the figure. The shaping is tested in the library; here the parameters and the refusals.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::{Value, json};

fn layer_count(info: &Value) -> usize {
    info["scenes"][0]["layers"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn modes_are_listed_and_each_line_reports_its_style() {
    let f = fixture(true, true).await;
    let modes = f.ok("get_stroke_modes", json!({})).await;
    assert_eq!(modes["styles"].as_array().map(Vec::len), Some(4));
    for (mode, style) in [
        ("line", "straight"),
        ("straighten", "straight"),
        ("smooth", "smooth"),
        ("ink", "ink"),
    ] {
        let out = f
            .ok(
                "draw_line",
                json!({ "points": [[2, 2], [10, 8], [20, 3]], "mode": mode }),
            )
            .await;
        assert_eq!(out["stroke_style"], style, "{out}");
        assert_eq!(out["object_drawing"], true);
    }
    let merged = f
        .ok(
            "draw_line",
            json!({ "points": [[2, 2], [10, 8]], "object_drawing": false }),
        )
        .await;
    assert_eq!(merged["object_drawing"], false);
}

#[tokio::test]
async fn bad_lines_and_figures_are_refused_and_change_nothing() {
    let f = fixture(true, true).await;
    let revision = f.revision().await;
    for args in [
        json!({ "points": [[1, 1]] }),
        json!({ "points": [[1, 1], [1, 1]] }),
        json!({ "points": [[1, 1], [5, 5]], "mode": "wavy" }),
        json!({ "points": [[1, 1], [5, 5]], "width": -1 }),
    ] {
        let (failed, _) = f.tool("draw_line", args).await;
        assert!(failed);
    }
    let (failed, _) = f.tool("add_stick_figure", json!({ "height": 1 })).await;
    assert!(failed);
    assert_eq!(f.revision().await, revision);
}

#[tokio::test]
async fn a_stick_figure_adds_six_layers_in_one_undo_step() {
    let f = fixture(true, true).await;
    let before = layer_count(&f.ok("get_info", json!({})).await);
    let out = f.ok("add_stick_figure", json!({})).await;
    assert_eq!(out["layers"].as_array().map(Vec::len), Some(6), "{out}");
    assert_eq!(layer_count(&f.ok("get_info", json!({})).await), before + 6);
    f.ok("undo", json!({})).await;
    assert_eq!(layer_count(&f.ok("get_info", json!({})).await), before);
}

#[tokio::test]
async fn a_rigged_stick_figure_is_one_layer_and_a_rig_in_one_undo_step() {
    let f = fixture(true, true).await;
    let before = layer_count(&f.ok("get_info", json!({})).await);
    let out = f.ok("add_stick_figure", json!({ "rig": true })).await;
    assert_eq!(out["rigged"], true, "{out}");
    assert_eq!(out["bones"].as_array().map(Vec::len), Some(10));
    assert_eq!(layer_count(&f.ok("get_info", json!({})).await), before + 1);
    let symbol = out["symbol"].as_str().expect("symbol").to_owned();
    let eval = f
        .ok("project_rig_eval", json!({ "symbol": symbol, "frame": 0 }))
        .await;
    assert_eq!(eval["bones"].as_array().map(Vec::len), Some(10), "{eval}");
    let (failed, _) = f
        .tool("add_stick_figure", json!({ "rig": true, "height": 1 }))
        .await;
    assert!(failed);
    f.ok("undo", json!({})).await;
    assert_eq!(layer_count(&f.ok("get_info", json!({})).await), before);
    let listed = f.ok("project_rigs", json!({})).await;
    assert_eq!(listed["rigs"].as_array().map(Vec::len), Some(0), "{listed}");
}
