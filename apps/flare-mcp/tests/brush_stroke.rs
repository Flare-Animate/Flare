//! The `brush_stroke` tool through the MCP server: the wiring of `flare_tools::brush`, one undo
//! step, write access, and the refusals that change nothing. What an outline is, is tested in the
//! library.
#![allow(clippy::expect_used)]

mod common;

use common::{Fixture, fixture};
use flare_document::{Content, PathSegment};
use serde_json::json;

/// The fills of the shapes on the first layer's keyframe at frame 0 in the saved project.
async fn saved_fills(f: &Fixture) -> Vec<[u8; 4]> {
    f.ok("save", json!({})).await;
    let doc = flare_storage::load(&f.path).expect("load");
    let layer = &doc.scenes()[0].timeline().layers()[0];
    let Some(span) = layer.span_at(0) else {
        return Vec::new();
    };
    (0..span.element_count())
        .filter_map(|i| match span.element(i) {
            Some(Content::Shape(shape)) => {
                let c = shape.fill();
                Some([c.r, c.g, c.b, c.a])
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn strokes_are_laid_in_their_color_as_one_undo_step() {
    let f = fixture(true, false).await;
    let before = f.revision().await;
    let done = f
        .ok(
            "brush_stroke",
            json!({
                "strokes": [
                    [[2.0, 5.0], [20.0, 5.0], [38.0, 5.0]],
                    [[2.0, 15.0, 0.4], [38.0, 15.0, 1.0]],
                    [[3.0, 3.0], [3.0, 3.0]],
                ],
                "size": 4,
                "color": "00ff0080",
                "flow": 50,
                "profile": "ink",
                "expected_revision": before,
            }),
        )
        .await;
    assert_eq!(done["drawn"], 2);
    assert_eq!(done["skipped"], json!([2]));
    assert!(done["revision"].as_u64() > Some(before));
    // Half the given alpha, for half the flow.
    assert_eq!(saved_fills(&f).await, vec![[0, 255, 0, 64]; 2]);
    f.ok("undo", json!({})).await;
    assert!(saved_fills(&f).await.is_empty());
}

#[tokio::test]
async fn refusals_say_why_and_change_nothing() {
    let read_only = fixture(false, false).await;
    let (refused, message) = read_only
        .tool(
            "brush_stroke",
            json!({ "strokes": [[[0.0, 0.0], [9.0, 9.0]]] }),
        )
        .await;
    assert!(
        refused && message.to_string().contains("read-only"),
        "{message}"
    );
    let f = fixture(true, false).await;
    let before = f.revision().await;
    let line = json!([[[0.0, 0.0], [9.0, 9.0]]]);
    for (arguments, says) in [
        (json!({ "strokes": [] }), "no strokes"),
        (
            json!({ "strokes": [[[1.0, 1.0], [1.0, 1.0]]] }),
            "draws nothing",
        ),
        (
            json!({ "strokes": [[[1.0], [2.0, 2.0]]] }),
            "point 0 of stroke 0",
        ),
        (json!({ "strokes": [[[1.0, 1.0, 3.0]]] }), "pressure"),
        (json!({ "strokes": line, "size": 0 }), "size must be"),
        (json!({ "strokes": line, "flow": 120 }), "flow must be"),
        (
            json!({ "strokes": line, "stabilizer": 99 }),
            "stabilizer must be",
        ),
        (
            json!({ "strokes": line, "profile": "airbrush" }),
            "no brush profile",
        ),
        (json!({ "strokes": line, "steady": "rope" }), "no steadying"),
        (json!({ "strokes": line, "mode": "fills" }), "no brush mode"),
        (
            json!({ "strokes": line, "steady": "string", "string_length": 0 }),
            "string length",
        ),
        (
            json!({ "strokes": line, "guide": "perspective" }),
            "takes 1 to 3 points",
        ),
        (json!({ "strokes": line, "color": "green" }), "color"),
        (json!({ "strokes": line, "duration": 0 }), "duration"),
        (
            json!({ "strokes": line, "layer": "00000000-0000-0000-0000-000000000000" }),
            "layer",
        ),
        (
            json!({ "strokes": line, "expected_revision": before + 5 }),
            "revision",
        ),
    ] {
        let (refused, message) = f.tool("brush_stroke", arguments.clone()).await;
        assert!(refused, "{arguments}");
        assert!(message.to_string().contains(says), "{arguments}: {message}");
    }
    assert_eq!(f.revision().await, before);
}

#[tokio::test]
async fn a_string_and_a_ruler_are_read_from_the_arguments() {
    let f = fixture(true, false).await;
    let done = f
        .ok(
            "brush_stroke",
            json!({
                "strokes": [[[2.0, 5.0], [20.0, 9.0], [38.0, 1.0]]],
                "size": 2,
                "steady": "string",
                "string_length": 5,
                "guide": "perspective",
                "guide_points": [[100.0, 5.0]],
            }),
        )
        .await;
    assert_eq!(done["drawn"], 1);
    f.ok("save", json!({})).await;
    let doc = flare_storage::load(&f.path).expect("load");
    let layer = &doc.scenes()[0].timeline().layers()[0];
    let Some(Content::Shape(shape)) = layer.span_at(0).and_then(|s| s.element(0)) else {
        panic!("a shape");
    };
    // On the level line to the vanishing point, ending a string short of the last point.
    let (mut low, mut high, mut right) = (f64::MAX, f64::MIN, f64::MIN);
    for segment in shape.path() {
        let points = match segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => vec![p],
            PathSegment::CubicTo(a, c, p) => vec![a, c, p],
            PathSegment::Close => vec![],
        };
        for p in points {
            let v = p.as_vec();
            (low, high, right) = (low.min(v.y), high.max(v.y), right.max(v.x));
        }
    }
    assert!(high - low < 2.5, "{low} to {high}");
    assert!(right < 37.0, "{right}");
}

#[tokio::test]
async fn a_stroke_inside_paints_only_the_fill_it_starts_in() {
    let f = fixture(true, false).await;
    f.ok(
        "draw_rect",
        json!({ "x": 0.0, "y": 0.0, "width": 20.0, "height": 20.0, "color": "ffdc00", "merge": true }),
    )
    .await;
    let done = f
        .ok(
            "brush_stroke",
            json!({
                "strokes": [[[10.0, 10.0], [35.0, 10.0]]],
                "size": 4,
                "color": "0000ff",
                "stabilizer": 0,
                "merge": true,
                "mode": "inside",
            }),
        )
        .await;
    assert_eq!(done["drawn"], 1);
    f.ok("save", json!({})).await;
    let doc = flare_storage::load(&f.path).expect("load");
    let span = doc.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .expect("keyframe");
    let blue_x: Vec<f64> = (0..span.element_count())
        .filter_map(|i| match span.element(i) {
            Some(Content::Shape(s)) if s.fill().b == 255 && s.fill().r == 0 => {
                Some(s.path().to_vec())
            }
            _ => None,
        })
        .flatten()
        .filter_map(|segment| match segment {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => Some(p.as_vec().x),
            _ => None,
        })
        .collect();
    assert!(!blue_x.is_empty());
    assert!(blue_x.iter().all(|x| *x <= 20.0 + 1e-6), "{blue_x:?}");
    // Behind, wholly over the square: nothing to paint, and nothing changes.
    let before = f.revision().await;
    let (refused, message) = f
        .tool(
            "brush_stroke",
            json!({
                "strokes": [[[5.0, 5.0], [8.0, 5.0]]],
                "size": 2,
                "stabilizer": 0,
                "merge": true,
                "mode": "behind",
            }),
        )
        .await;
    assert!(
        refused && message.to_string().contains("nothing of the strokes"),
        "{message}"
    );
    assert_eq!(f.revision().await, before);
}

#[tokio::test]
async fn paint_brush_lines_are_strokes_in_the_color_with_a_width_profile_and_no_modes() {
    let f = fixture(true, false).await;
    let before = f.revision().await;
    let done = f
        .ok(
            "brush_stroke",
            json!({
                "strokes": [[[2.0, 5.0, 1.0], [20.0, 5.0, 0.2], [38.0, 5.0, 0.2]]],
                "size": 4,
                "color": "ff0000",
                "paint_brush": true,
                "expected_revision": before,
            }),
        )
        .await;
    assert_eq!(done["drawn"], 1);
    f.ok("save", json!({})).await;
    let doc = flare_storage::load(&f.path).expect("load");
    let span = doc.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .expect("keyframe");
    let shape = match span.element(0) {
        Some(Content::Shape(shape)) => shape.clone(),
        _ => panic!("a shape"),
    };
    assert_eq!(shape.fill().a, 0, "a line is painted by its stroke alone");
    assert!(
        shape
            .stroke()
            .is_some_and(|s| (s.width() - 4.0).abs() < 1e-9)
    );
    assert!(shape.width().is_some(), "pressure makes a width profile");
    let (refused, message) = f
        .tool(
            "brush_stroke",
            json!({
                "strokes": [[[2.0, 5.0], [38.0, 5.0]]],
                "paint_brush": true,
                "mode": "behind",
                "expected_revision": f.revision().await,
            }),
        )
        .await;
    assert!(
        refused && message.to_string().contains("no modes"),
        "{message}"
    );
}

#[tokio::test]
async fn an_art_brush_lays_a_library_symbol_along_a_stroke_and_refuses_what_it_cannot() {
    let f = fixture(true, false).await;
    f.ok(
        "add_symbol",
        json!({ "name": "Dash", "x": -5, "y": -1, "width": 10, "height": 2, "color": "0000FF" }),
    )
    .await;
    let stretched = f
        .ok(
            "brush_stroke",
            json!({ "strokes": [[[0.0, 20.0], [100.0, 20.0]]], "size": 6.0, "art": "Dash" }),
        )
        .await;
    assert!(
        stretched["drawn"].as_u64().is_some_and(|n| n >= 1),
        "{stretched}"
    );
    let repeated = f
        .ok(
            "brush_stroke",
            json!({ "strokes": [[[0.0, 40.0], [100.0, 40.0]]], "size": 2.0, "art": "Dash", "art_kind": "pattern" }),
        )
        .await;
    assert!(
        repeated["drawn"].as_u64().is_some_and(|n| n >= 10),
        "{repeated}"
    );
    let (failed, refused) = f
        .tool(
            "brush_stroke",
            json!({ "strokes": [[[0.0, 0.0], [9.0, 0.0]]], "art": "Nope" }),
        )
        .await;
    assert!(
        failed && refused.to_string().contains("no symbol named"),
        "{refused}"
    );
    let (failed, both) = f
        .tool(
            "brush_stroke",
            json!({ "strokes": [[[0.0, 0.0], [9.0, 0.0]]], "art": "Dash", "paint_brush": true }),
        )
        .await;
    assert!(failed && both.to_string().contains("not both"), "{both}");
}
