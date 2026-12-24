//! Shape fills beyond the two-colour gradient: radial and multi-stop gradients, spreads and
//! bitmap fills, which are written at a newer schema version so older builds refuse them.
use super::*;
use flare_core::BitmapId;
use flare_document::{Bitmap, BitmapFill, Gradient, GradientKind, GradientStop, Spread};
use glamx::DVec2;

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);
const GREEN: Rgba8 = Rgba8::opaque(0, 255, 0);
const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn stop(offset: f64, color: Rgba8) -> GradientStop {
    GradientStop::new(offset, color).expect("stop")
}

fn layer_of(shape: Shape) -> Layer {
    let span = FrameSpan::new(0, NonZeroU32::new(1).expect("nz"), Content::Shape(shape));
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

fn radial_document() -> Document {
    let radial = Gradient::new(
        GradientKind::Radial,
        point(10.0, 10.0),
        point(20.0, 10.0),
        Spread::Reflect,
        &[stop(0.0, RED), stop(0.4, GREEN), stop(1.0, BLUE)],
    )
    .expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, RED)
        .expect("rect")
        .with_gradient(radial);
    document_of(vec![layer_of(shape)], vec![])
}

fn version_of(path: &std::path::Path) -> i64 {
    Connection::open(path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}

#[test]
fn radial_multi_stop_gradients_round_trip_with_their_stops_and_spread() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("r.flare");
    let document = radial_document();
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let Content::Shape(shape) = loaded.scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("a shape expected");
    };
    let gradient = shape.gradient().expect("gradient");
    assert_eq!(gradient.kind(), GradientKind::Radial);
    assert_eq!(gradient.spread(), Spread::Reflect);
    assert_eq!(gradient.stops().len(), 3);
    assert_eq!(gradient.stops()[1].color(), GREEN);
    assert_eq!(version_of(&path), crate::records::FILL_SCHEMA_VERSION);
}

#[test]
fn bitmap_fills_round_trip_with_their_picture_and_placement() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("b.flare");
    let picture = Bitmap::new(
        BitmapId::new(),
        "tile",
        2,
        2,
        [RED, GREEN, BLUE, RED]
            .iter()
            .flat_map(|c| [c.r, c.g, c.b, c.a])
            .collect(),
    )
    .expect("bitmap");
    let transform = Transform2D::new(DAffine2::from_scale(DVec2::splat(3.0))).expect("finite");
    let fill = BitmapFill::new(picture.id(), transform, true, true).expect("fill");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, RED)
        .expect("rect")
        .with_bitmap_fill(fill);
    let document = document_of(vec![layer_of(shape)], vec![picture]);
    save(&document, &path).expect("save");
    assert_eq!(load(&path).expect("load"), document);
    assert_eq!(version_of(&path), crate::records::FILL_SCHEMA_VERSION);
}

#[test]
fn plain_fills_keep_the_version_older_builds_read() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("p.flare");
    let linear = Gradient::linear(point(0.0, 0.0), point(5.0, 0.0), RED, BLUE).expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, RED)
        .expect("rect")
        .with_gradient(linear);
    let document = document_of(vec![layer_of(shape)], vec![]);
    save(&document, &path).expect("save");
    assert_eq!(version_of(&path), crate::records::SCHEMA_VERSION);
    assert_eq!(load(&path).expect("load"), document);
}

#[test]
fn a_fill_version_is_refused_by_an_older_schema_reader() {
    assert!(crate::records::check_schema_version(crate::records::FILL_SCHEMA_VERSION).is_ok());
    assert!(
        crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION + 1).is_err()
    );
}

#[test]
fn a_picture_fill_naming_a_picture_not_in_the_document_is_refused() {
    let picture = Bitmap::new(BitmapId::new(), "gone", 1, 1, vec![0, 0, 0, 255]).expect("bitmap");
    let fill = BitmapFill::new(picture.id(), Transform2D::IDENTITY, false, false).expect("fill");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 4.0, 4.0, RED)
        .expect("rect")
        .with_bitmap_fill(fill);
    let built = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(
            SceneId::new(),
            "S",
            Timeline::new(vec![layer_of(shape)]),
        )],
        vec![],
    )
    .expect("document")
    .with_bitmaps(vec![]);
    assert!(
        built.is_err(),
        "the library must hold the picture a fill names"
    );
}
