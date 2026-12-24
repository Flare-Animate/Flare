//! A Rectangle or Oval Primitive: saved and opened with its corners and angles, at a schema
//! version older builds refuse by name; an ordinary shape keeps the version older builds read.
#![allow(clippy::expect_used)]
use super::*;
use flare_document::Primitive;

const BLUE: Rgba8 = Rgba8::opaque(0x33, 0x66, 0xcc);

fn layer_of(content: Content) -> Layer {
    let span = FrameSpan::new(0, NonZeroU32::new(1).expect("nz"), content);
    Layer::new(LayerId::new(), "L", vec![span]).expect("layer")
}

fn document_of(layers: Vec<Layer>) -> Document {
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(layers))],
        vec![],
    )
    .expect("document")
}

fn version_of(path: &std::path::Path) -> i64 {
    Connection::open(path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}

/// A rectangle drawn as its primitive: its outline is the one the parameters draw.
fn primitive_rect(primitive: Primitive) -> Shape {
    let outline = primitive.outline().expect("outline");
    Shape::new(ShapeId::new(), outline, BLUE)
        .expect("shape")
        .with_primitive(primitive)
}

fn saved_and_opened(shape: Shape, name: &str) -> (Document, std::path::PathBuf, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join(name);
    let document = document_of(vec![layer_of(Content::Shape(shape))]);
    save(&document, &path).expect("save");
    (document, path, dir)
}

#[test]
fn a_primitive_round_trips_with_its_parameters_and_needs_the_primitive_version() {
    let shape = primitive_rect(Primitive::Rect {
        w: 120.0,
        h: 80.0,
        radii: [10.0, 0.0, -15.0, 4.0],
    });
    let (document, path, _dir) = saved_and_opened(shape, "primitive.flare");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let Content::Shape(back) = &loaded.scenes()[0].timeline().layers()[0].spans()[0]
        .elements()
        .next()
        .expect("element")
    else {
        panic!("a shape");
    };
    assert!(
        back.live_primitive().is_some(),
        "still a primitive after a save"
    );
    assert_eq!(version_of(&path), crate::records::PRIMITIVE_SCHEMA_VERSION);
    assert!(crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION).is_ok());
    assert!(
        crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION + 1).is_err()
    );
}

#[test]
fn an_oval_part_round_trips_with_its_angles_and_hole() {
    let shape = primitive_rect(Primitive::Oval {
        w: 60.0,
        h: 40.0,
        start: 20.0,
        end: 300.0,
        inner: 0.35,
        closed: false,
    });
    let (_, path, _dir) = saved_and_opened(shape, "oval.flare");
    let loaded = load(&path).expect("load");
    let Content::Shape(back) = &loaded.scenes()[0].timeline().layers()[0].spans()[0]
        .elements()
        .next()
        .expect("element")
    else {
        panic!("a shape");
    };
    assert_eq!(
        back.live_primitive(),
        Some(Primitive::Oval {
            w: 60.0,
            h: 40.0,
            start: 20.0,
            end: 300.0,
            inner: 0.35,
            closed: false
        })
    );
}

#[test]
fn an_ordinary_shape_keeps_the_version_older_builds_read() {
    let plain = Shape::new(
        ShapeId::new(),
        primitive_rect(Primitive::Rect {
            w: 10.0,
            h: 10.0,
            radii: [0.0; 4],
        })
        .path()
        .to_vec(),
        BLUE,
    )
    .expect("shape");
    let (document, path, _dir) = saved_and_opened(plain, "plain.flare");
    assert_eq!(version_of(&path), crate::records::SCHEMA_VERSION);
    assert_eq!(load(&path).expect("load"), document);
}
