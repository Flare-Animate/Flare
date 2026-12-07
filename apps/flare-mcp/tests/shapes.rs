//! `draw_oval`, `draw_polystar` and `draw_pen`: the Oval, PolyStar and Pen tools. The shapes are
//! tested in `flare_tools::shape_tools`; here the arguments, the reply, a rendered pixel, one undo
//! step and the refusals.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

fn pixel(path: &str, x: u32, y: u32) -> [u8; 4] {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("open"));
    let mut reader = png::Decoder::new(file).read_info().expect("info");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buf).expect("frame");
    let at = ((y * info.width + x) * 4) as usize;
    [buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]
}

async fn elements(f: &common::Fixture) -> u64 {
    let info = f.ok("get_info", json!({})).await;
    info["scenes"][0]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .filter_map(|l| l["elements"].as_u64())
        .sum()
}

#[tokio::test]
async fn an_oval_renders_reports_its_stroke_style_and_undoes_in_one_step() {
    // The fixture's stage is 40 by 20.
    let f = fixture(true, true).await;
    let drawn = f
        .ok(
            "draw_oval",
            json!({ "x": 2, "y": 2, "width": 36, "height": 16, "color": "00FF00",
                "stroke": "000000", "stroke_style": "dotted" }),
        )
        .await;
    assert_eq!(drawn["shape"], "oval", "{drawn}");
    assert_eq!(drawn["stroke_style"], "dotted");
    assert_eq!(drawn["object_drawing"], true);
    let out = f
        .ok("export_png", json!({ "frame": 0, "name": "oval" }))
        .await;
    let path = out["path"].as_str().expect("path");
    assert_eq!(pixel(path, 20, 10), [0, 255, 0, 255], "inside");
    assert_eq!(
        pixel(path, 3, 3)[..3],
        [255, 255, 255],
        "the box corner is outside"
    );
    f.ok("undo", json!({})).await;
    assert_eq!(elements(&f).await, 0);
}

#[tokio::test]
async fn polystar_makes_a_polygon_or_a_star_and_merge_is_object_drawing_off() {
    let f = fixture(true, true).await;
    let polygon = f
        .ok(
            "draw_polystar",
            json!({ "center": [20, 10], "radius": 9, "sides": 6, "color": "FF0000" }),
        )
        .await;
    assert_eq!(
        (polygon["shape"].as_str(), polygon["sides"].as_u64()),
        (Some("polygon"), Some(6))
    );
    assert_eq!(polygon["stroke_style"], serde_json::Value::Null);
    let star = f
        .ok(
            "draw_polystar",
            json!({ "center": [20, 10], "radius": 9, "inner": 0.4, "object_drawing": false }),
        )
        .await;
    assert_eq!(star["shape"], "star", "{star}");
    assert_eq!(star["object_drawing"], false);
    let merged = f
        .ok(
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 3, "height": 3, "merge": true, "object_drawing": true }),
        )
        .await;
    assert_eq!(merged["object_drawing"], false, "merge wins");
}

#[tokio::test]
async fn a_pen_path_is_a_filled_shape_when_closed_and_a_line_when_open() {
    let f = fixture(true, true).await;
    let closed = f
        .ok(
            "draw_pen",
            json!({ "points": [{"x": 2, "y": 2}, {"x": 38, "y": 2}, {"x": 20, "y": 18}],
                "closed": true, "color": "0000FF" }),
        )
        .await;
    assert_eq!(closed["closed"], true, "{closed}");
    let out = f
        .ok("export_png", json!({ "frame": 0, "name": "pen" }))
        .await;
    assert_eq!(
        pixel(out["path"].as_str().expect("path"), 20, 6),
        [0, 0, 255, 255]
    );
    let curve = f
        .ok(
            "draw_pen",
            json!({ "points": [{"x": 1, "y": 19, "handle": [10, 5]}, {"x": 39, "y": 19}],
                "color": "FF0000", "stroke_width": 3 }),
        )
        .await;
    assert_eq!(curve["closed"], false, "{curve}");
    assert_eq!(curve["stroke_style"], "solid", "an open path is stroked");
    let by_click = f
        .ok(
            "draw_pen",
            json!({ "points": [{"x": 2, "y": 2}, {"x": 30, "y": 2}, {"x": 16, "y": 14}, {"x": 3, "y": 3}] }),
        )
        .await;
    assert_eq!(
        by_click["closed"], true,
        "a last click on the first point closes it"
    );
    assert_eq!(
        by_click["stroke_style"],
        serde_json::Value::Null,
        "filled, not outlined"
    );
    assert_eq!(elements(&f).await, 3);
}

#[tokio::test]
async fn bad_shapes_are_refused_and_change_nothing() {
    let f = fixture(true, true).await;
    let revision = f.revision().await;
    let cases = [
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 0, "height": 5 }),
        ),
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 5, "height": 5, "color": "zz" }),
        ),
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 5, "height": 5, "stroke_style": "dashed" }),
        ),
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 5, "height": 5, "stroke": "000000", "stroke_style": "wavy" }),
        ),
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 5, "height": 5, "layer": "not-a-layer" }),
        ),
        (
            "draw_polystar",
            json!({ "center": [5, 5], "radius": 5, "sides": 2 }),
        ),
        ("draw_polystar", json!({ "center": [5, 5], "radius": 0 })),
        (
            "draw_polystar",
            json!({ "center": [5, 5], "radius": 5, "inner": 2 }),
        ),
        ("draw_pen", json!({ "points": [{"x": 1, "y": 1}] })),
        (
            "draw_pen",
            json!({ "points": [{"x": 1, "y": 1}, {"x": 5, "y": 5}], "closed": true }),
        ),
        (
            "draw_pen",
            json!({ "points": [{"x": 1, "y": 1}, {"x": 20, "y": 2}, {"x": 9, "y": 9}, {"x": 1, "y": 1}, {"x": 5, "y": 5}] }),
        ),
    ];
    for (tool, args) in cases {
        let (failed, message) = f.tool(tool, args.clone()).await;
        assert!(failed, "{tool} {args}: {message}");
    }
    assert_eq!(f.revision().await, revision);
}

#[tokio::test]
async fn a_read_only_server_refuses_to_draw() {
    let f = fixture(false, true).await;
    for (tool, args) in [
        (
            "draw_oval",
            json!({ "x": 0, "y": 0, "width": 5, "height": 5 }),
        ),
        ("draw_polystar", json!({ "center": [5, 5], "radius": 5 })),
        (
            "draw_pen",
            json!({ "points": [{"x": 1, "y": 1}, {"x": 5, "y": 5}] }),
        ),
    ] {
        let (failed, _) = f.tool(tool, args).await;
        assert!(failed, "{tool}");
    }
}
