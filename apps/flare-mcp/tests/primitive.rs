//! The Rectangle and Oval Primitives through the MCP server: drawn from a box, their options set
//! as one undo step each, read back, and refused when an option is the wrong kind or out of range.
#![allow(clippy::expect_used)]

mod common;

use common::fixture;
use serde_json::json;

#[tokio::test]
async fn a_rectangle_primitive_takes_new_corner_radii_as_one_undo_step() {
    let f = fixture(true, false).await;
    let drawn = f
        .ok(
            "draw_rect_primitive",
            json!({ "x": 0.0, "y": 0.0, "width": 80.0, "height": 40.0, "radius": 8.0 }),
        )
        .await;
    assert_eq!(drawn["primitive"]["kind"], "rect", "{drawn}");
    let set = f
        .ok(
            "set_primitive",
            json!({ "at": 0, "radii": [0.0, 0.0, 0.0, 12.0] }),
        )
        .await;
    assert_eq!(set["changed"], true, "{set}");
    assert_eq!(set["primitive"]["radii"], json!([0.0, 0.0, 0.0, 12.0]));
    let shown = f.ok("show_primitive", json!({ "at": 0 })).await;
    assert_eq!(
        shown["primitive"]["radii"],
        json!([0.0, 0.0, 0.0, 12.0]),
        "{shown}"
    );
    f.ok("undo", json!({})).await;
    let shown = f.ok("show_primitive", json!({ "at": 0 })).await;
    assert_eq!(
        shown["primitive"]["radii"],
        json!([8.0, 8.0, 8.0, 8.0]),
        "back after undo: {shown}"
    );
    // Setting the same options is no edit.
    let same = f
        .ok("set_primitive", json!({ "at": 0, "radius": 8.0 }))
        .await;
    assert_eq!(same["changed"], false, "{same}");
}

#[tokio::test]
async fn an_oval_primitive_takes_its_angles_and_hole_and_refuses_a_rectangles_option() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_oval_primitive",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0, "fill": "FF0000", "stroke": "000000" }),
    )
    .await;
    let set = f
        .ok(
            "set_primitive",
            json!({ "at": 0, "arc_start": 0.0, "arc_end": 270.0, "inner": 50.0 }),
        )
        .await;
    assert_eq!(set["primitive"]["end"], 270.0, "{set}");
    assert_eq!(set["primitive"]["inner"], 50.0, "{set}");
    let (refused, text) = f
        .tool("set_primitive", json!({ "at": 0, "radius": 3.0 }))
        .await;
    assert!(refused && text.to_string().contains("radii"), "{text}");
    let (refused, text) = f
        .tool("set_primitive", json!({ "at": 0, "inner": 120.0 }))
        .await;
    assert!(refused && text.to_string().contains("99"), "{text}");
}

#[tokio::test]
async fn a_reshaped_primitive_is_refused_by_name() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect_primitive",
        json!({ "x": 0.0, "y": 0.0, "width": 80.0, "height": 40.0 }),
    )
    .await;
    // Bent by the Envelope, the outline is no longer the one the parameters draw.
    f.ok(
        "envelope_bend",
        json!({ "at": 0, "elements": [0], "index": 15, "x": 120.0, "y": 80.0 }),
    )
    .await;
    let (refused, text) = f
        .tool("set_primitive", json!({ "at": 0, "radius": 3.0 }))
        .await;
    assert!(
        refused && text.to_string().contains("ordinary shape"),
        "{text}"
    );
}

#[tokio::test]
async fn break_apart_makes_a_primitive_an_ordinary_shape_and_undo_brings_it_back() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect_primitive",
        json!({ "x": 0.0, "y": 0.0, "width": 80.0, "height": 40.0, "radius": 8.0 }),
    )
    .await;
    let broken = f.ok("break_apart_primitive", json!({ "at": 0 })).await;
    assert_eq!(broken["changed"], true, "{broken}");
    let (failed, shown) = f.tool("show_primitive", json!({ "at": 0 })).await;
    assert!(
        failed
            && shown
                .to_string()
                .contains("not a Rectangle or Oval Primitive"),
        "{shown}"
    );
    let (failed, again) = f.tool("break_apart_primitive", json!({ "at": 0 })).await;
    assert!(
        failed
            && again
                .to_string()
                .contains("not a Rectangle or Oval Primitive"),
        "{again}"
    );
    f.ok("undo", json!({})).await;
    let shown = f.ok("show_primitive", json!({ "at": 0 })).await;
    assert_eq!(shown["primitive"]["kind"], "rect", "{shown}");
}
