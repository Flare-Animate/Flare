//! Asset Warp in a SWF: a bent shape is published as its bent outline, and the publish says that
//! the pins were not kept, so nothing is lost without a word.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Timeline, Warp, WarpPin};
use flare_publish::{PublishOptions, publish_swf};

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn movie(warp: Option<Warp>) -> Document {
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

#[test]
fn a_bent_shape_publishes_with_a_note_that_its_pins_are_not_kept() {
    let warp = Warp::new(
        vec![WarpPin::placed(pt(10.0, 10.0)).moved_to(pt(18.0, 10.0))],
        16,
    )
    .expect("warp");
    let bent = publish_swf(&movie(Some(warp)), &PublishOptions::default()).expect("publish");
    let straight = publish_swf(&movie(None), &PublishOptions::default()).expect("publish");
    assert_ne!(
        bent.bytes, straight.bytes,
        "the bent outline is what is written"
    );
    assert!(
        bent.diagnostics
            .iter()
            .any(|d| d.message.contains("pins are not kept")),
        "{:?}",
        bent.diagnostics
    );
    assert!(
        !straight
            .diagnostics
            .iter()
            .any(|d| d.message.contains("Asset Warp")),
        "a straight shape says nothing about warps"
    );
}
