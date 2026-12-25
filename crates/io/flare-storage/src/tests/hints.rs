//! Shape hints: saved and opened unchanged, at a schema version older builds refuse by name, and
//! a shape tween without hints keeps the version older builds read.
#![allow(clippy::expect_used)]
use super::*;
use flare_document::{ShapeHint, Tween};

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn square(size: f64) -> Shape {
    let path = vec![
        PathSegment::MoveTo(point(0.0, 0.0)),
        PathSegment::LineTo(point(size, 0.0)),
        PathSegment::LineTo(point(size, size)),
        PathSegment::LineTo(point(0.0, size)),
        PathSegment::Close,
    ];
    Shape::new(ShapeId::new(), path, RED).expect("square")
}

fn tweening(hints: Vec<ShapeHint>) -> FrameSpan {
    FrameSpan::new(
        0,
        NonZeroU32::new(4).expect("nz"),
        Content::Shape(square(10.0)),
    )
    .with_tween(Tween::Shape)
    .with_hints(hints)
    .expect("hints on a shape tween")
}

fn document_of(span: FrameSpan) -> Document {
    let layer = Layer::new(LayerId::new(), "L", vec![span]).expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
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

#[test]
fn shape_hints_round_trip_and_need_the_hints_version() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("hints.flare");
    let hints = vec![
        ShapeHint::new(point(0.0, 0.0), point(10.0, 10.0)),
        ShapeHint::new(point(5.0, 0.0), point(2.5, 3.0)),
    ];
    let document = document_of(tweening(hints.clone()));
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let span = &loaded.scenes()[0].timeline().layers()[0].spans()[0];
    assert_eq!(span.hints(), hints.as_slice());
    assert_eq!(version_of(&path), crate::records::HINTS_SCHEMA_VERSION);
    assert!(crate::records::check_schema_version(crate::records::HINTS_SCHEMA_VERSION).is_ok());
    assert!(
        crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION + 1).is_err()
    );
}

#[test]
fn a_shape_tween_without_hints_keeps_the_version_older_builds_read() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("plain.flare");
    let document = document_of(tweening(Vec::new()));
    save(&document, &path).expect("save");
    assert_eq!(version_of(&path), crate::records::SCHEMA_VERSION);
    assert_eq!(load(&path).expect("load"), document);
}
