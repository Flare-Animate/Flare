//! Asset Warp in XFL: a bent outline is written at its bent points, and the export reports that the
//! pins are not kept, so nothing is lost without a word.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Timeline, Warp, WarpPin};
use flare_export::export_xfl;

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn document(warp: Option<Warp>) -> Document {
    let shape = Shape::rect(
        ShapeId::new(),
        0.0,
        0.0,
        20.0,
        20.0,
        Rgba8::opaque(200, 0, 0),
    )
    .expect("rect");
    let shape = match warp {
        Some(warp) => shape.with_warp(warp),
        None => shape,
    };
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape))],
    )
    .expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
}

fn timeline_text(document: &Document) -> (String, Vec<String>) {
    let output = export_xfl(document).expect("export");
    let text = output
        .files
        .iter()
        .find(|(_, body)| body.contains("<DOMLayer"))
        .expect("the layer file")
        .1
        .clone();
    let notes = output
        .diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect();
    (text, notes)
}

#[test]
fn a_bent_outline_is_written_at_its_bent_points_and_reported() {
    let warp = Warp::new(
        vec![WarpPin::placed(pt(10.0, 10.0)).moved_to(pt(18.0, 10.0))],
        16,
    )
    .expect("warp");
    let (bent, notes) = timeline_text(&document(Some(warp)));
    let (straight, _) = timeline_text(&document(None));
    assert_ne!(bent, straight, "the bent shape is written differently");
    assert!(
        notes.iter().any(|m| m.contains("pins are not kept")),
        "{notes:?}"
    );
}

#[test]
fn a_straight_shape_has_no_warp_note() {
    let (_, notes) = timeline_text(&document(None));
    assert!(!notes.iter().any(|m| m.contains("Asset Warp")), "{notes:?}");
}
