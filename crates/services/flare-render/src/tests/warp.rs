//! Asset Warp drawn: a shape's outline and a picture's mesh move with their pins, and a straight
//! element draws as it always did.
use super::*;
use flare_core::{BitmapId, DocumentPoint, InstanceId};
use flare_document::{Bitmap, BitmapInstance, Warp};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

/// One pin at (`from`) dragged to (`to`): the whole element moves with it.
fn dragged(from: (f64, f64), to: (f64, f64)) -> Warp {
    Warp::empty()
        .with_pin_added(point(from.0, from.1))
        .expect("pin")
        .with_pin_moved(0, point(to.0, to.1))
        .expect("move")
}

fn one_shape(shape: Shape) -> (Document, SceneId) {
    scene_with(vec![span(Content::Shape(shape))], vec![])
}

fn red_at(image: &Image, x: u32, y: u32) -> bool {
    image.pixel(x, y).expect("pixel") == RED
}

#[test]
fn a_straight_shape_is_drawn_where_it_is() {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 20.0, 20.0, RED).expect("rect");
    let (doc, id) = one_shape(shape);
    let image = draw_sized(&doc, id, Rgba8::WHITE, 40, 20);
    assert!(red_at(&image, 2, 10));
    assert!(!red_at(&image, 25, 10));
}

#[test]
fn a_warped_shape_is_drawn_where_its_pin_took_it() {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 20.0, 20.0, RED)
        .expect("rect")
        .with_warp(dragged((10.0, 10.0), (18.0, 10.0)));
    let (doc, id) = one_shape(shape);
    let image = draw_sized(&doc, id, Rgba8::WHITE, 40, 20);
    assert!(red_at(&image, 25, 10), "the shape moved right with its pin");
    assert!(!red_at(&image, 2, 10), "and left its old place");
}

#[test]
fn a_bent_picture_is_drawn_through_its_mesh() {
    let picture = Bitmap::new(
        BitmapId::new(),
        "red",
        20,
        20,
        [255u8, 0, 0, 255].repeat(400),
    )
    .expect("bitmap");
    let placed = BitmapInstance::new(InstanceId::new(), picture.id(), Transform2D::IDENTITY)
        .with_warp(dragged((10.0, 10.0), (18.0, 10.0)));
    let layer =
        Layer::new(LayerId::new(), "L", vec![span(Content::Bitmap(placed))]).expect("layer");
    let doc = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("doc")
    .with_bitmaps(vec![picture])
    .expect("bitmaps");
    let scene = doc.scenes()[0].id();
    let image = draw_sized(&doc, scene, Rgba8::WHITE, 40, 20);
    assert!(
        red_at(&image, 25, 10),
        "the mesh carries the picture across"
    );
    assert!(!red_at(&image, 2, 10), "and leaves its old place");
}
