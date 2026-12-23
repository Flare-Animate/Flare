//! Asset Warp in SVG: a bent outline is written as its warped points, and a bent picture as its
//! mesh of cells, each clipped and placed where the warp put it, so the file shows the warp.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{
    BitmapId, DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId, Transform2D,
};
use flare_document::{
    Bitmap, BitmapInstance, Content, Document, FrameSpan, Layer, Scene, Shape, Timeline, Warp,
};
use flare_export::svg::frame_svg;
use glamx::DAffine2;

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

/// One pin at (10, 10) dragged to (18, 10): the element moves right by eight.
fn dragged() -> Warp {
    Warp::empty()
        .with_pin_added(point(10.0, 10.0))
        .expect("pin")
        .with_pin_moved(0, point(18.0, 10.0))
        .expect("move")
}

fn svg_of(content: Content, pictures: Vec<Bitmap>) -> String {
    let scene = SceneId::new();
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, content)],
    )
    .expect("layer");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(pictures)
    .expect("bitmaps");
    let frame = flare_eval::evaluate_frame(&document, scene, 0).expect("frame");
    frame_svg(&frame, 40, 40, Rgba8::TRANSPARENT)
        .expect("svg")
        .text
}

#[test]
fn a_bent_outline_is_written_at_its_warped_points() {
    let shape = Shape::rect(
        ShapeId::new(),
        0.0,
        0.0,
        20.0,
        20.0,
        Rgba8::opaque(255, 0, 0),
    )
    .expect("rect")
    .with_warp(dragged());
    let text = svg_of(Content::Shape(shape), vec![]);
    assert!(
        text.contains("8 0"),
        "the outline starts at the moved corner: {text}"
    );
}

#[test]
fn a_bent_picture_is_written_as_clipped_cells_of_one_image() {
    let picture = Bitmap::new(BitmapId::new(), "p", 20, 20, vec![255; 1600]).expect("bitmap");
    let placed = BitmapInstance::new(
        flare_core::InstanceId::new(),
        picture.id(),
        Transform2D::new(DAffine2::IDENTITY).expect("t"),
    )
    .with_warp(dragged());
    let text = svg_of(Content::Bitmap(placed), vec![picture]);
    assert_eq!(text.matches("<image id=\"pic0\"").count(), 1, "{text}");
    assert!(text.matches("<use ").count() >= 16, "{text}");
    assert!(text.contains("clip-path=\"url(#pic0cell0)\""), "{text}");
}
