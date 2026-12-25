//! Asset Warp's pins on shapes and bitmap instances: saved and opened unchanged, at a schema
//! version older builds refuse by name, and a straight project keeps the older version.
use super::*;
use flare_core::{BitmapId, InstanceId};
use flare_document::{Bitmap, BitmapInstance, Warp, WarpPin};

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn warp() -> Warp {
    Warp::new(
        vec![
            WarpPin::placed(point(1.0, 2.0)).moved_to(point(3.0, -4.0)),
            WarpPin::placed(point(9.0, 9.0)),
        ],
        8,
    )
    .expect("warp")
}

fn layer_of(content: Content) -> Layer {
    let span = FrameSpan::new(0, NonZeroU32::new(1).expect("nz"), content);
    Layer::new(LayerId::new(), "L", vec![span]).expect("layer")
}

fn document_of(layers: Vec<Layer>, bitmaps: Vec<Bitmap>) -> Document {
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(layers))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(bitmaps)
    .expect("bitmaps")
}

fn version_of(path: &std::path::Path) -> i64 {
    Connection::open(path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}

#[test]
fn a_warped_shape_round_trips_with_its_pins_and_needs_the_warp_version() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("shape.flare");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, RED)
        .expect("rect")
        .with_warp(warp());
    let document = document_of(vec![layer_of(Content::Shape(shape))], vec![]);
    save(&document, &path).expect("save");
    assert_eq!(load(&path).expect("load"), document);
    assert_eq!(version_of(&path), crate::records::WARP_SCHEMA_VERSION);
    assert!(crate::records::check_schema_version(crate::records::WARP_SCHEMA_VERSION).is_ok());
    assert!(
        crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION + 1).is_err()
    );
}

#[test]
fn a_warped_bitmap_round_trips_with_its_mesh_grid() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("bitmap.flare");
    let picture = Bitmap::new(BitmapId::new(), "pic", 2, 2, vec![255; 16]).expect("bitmap");
    let placed = BitmapInstance::new(InstanceId::new(), picture.id(), Transform2D::IDENTITY)
        .with_warp(warp());
    let document = document_of(vec![layer_of(Content::Bitmap(placed))], vec![picture]);
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let Content::Bitmap(instance) = loaded.scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("a bitmap expected");
    };
    assert_eq!(instance.warp().expect("warp").grid(), 8);
    assert_eq!(version_of(&path), crate::records::WARP_SCHEMA_VERSION);
}

#[test]
fn a_straight_shape_keeps_the_version_older_builds_read() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("straight.flare");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, RED).expect("rect");
    let document = document_of(vec![layer_of(Content::Shape(shape))], vec![]);
    save(&document, &path).expect("save");
    assert_eq!(version_of(&path), crate::records::SCHEMA_VERSION);
    assert_eq!(load(&path).expect("load"), document);
}
