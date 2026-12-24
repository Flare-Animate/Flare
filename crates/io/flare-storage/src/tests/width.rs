//! A stroke that varies in width: saved and opened unchanged, at a schema version older builds
//! refuse by name, and a uniform stroke keeps the version older builds read.
#![allow(clippy::expect_used)]
use super::*;
use flare_document::{ProfilePreset, WidthPoint, WidthProfile};

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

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

fn tapered_line() -> Shape {
    let line = vec![
        PathSegment::MoveTo(DocumentPoint::new(0.0, 0.0).expect("finite")),
        PathSegment::LineTo(DocumentPoint::new(100.0, 0.0).expect("finite")),
    ];
    Shape::new(ShapeId::new(), line, RED)
        .expect("line")
        .with_stroke(Stroke::new(6.0, RED).expect("stroke"))
        .with_width(ProfilePreset::TaperBoth.profile().expect("a profile"))
}

#[test]
fn a_varying_stroke_round_trips_and_needs_the_width_version() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("width.flare");
    let document = document_of(vec![layer_of(Content::Shape(tapered_line()))]);
    save(&document, &path).expect("save");
    assert_eq!(load(&path).expect("load"), document);
    assert_eq!(version_of(&path), crate::records::WIDTH_SCHEMA_VERSION);
    assert!(crate::records::check_schema_version(crate::records::WIDTH_SCHEMA_VERSION).is_ok());
    assert!(
        crate::records::check_schema_version(crate::records::PRIMITIVE_SCHEMA_VERSION + 1).is_err()
    );
}

#[test]
fn a_uniform_stroke_keeps_the_version_older_builds_read() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("uniform.flare");
    let shape = tapered_line().without_width();
    let document = document_of(vec![layer_of(Content::Shape(shape))]);
    save(&document, &path).expect("save");
    assert_eq!(version_of(&path), crate::records::SCHEMA_VERSION);
    assert_eq!(load(&path).expect("load"), document);
}

#[test]
fn a_stored_profile_that_is_corrupt_is_refused() {
    use crate::wire::width::build_width;
    assert!(
        build_width(vec![[0.5, f32::NAN, 1.0]]).is_err(),
        "not a number"
    );
    assert!(
        build_width(vec![[0.5, 1.0, 1.0]; 65]).is_err(),
        "too many points"
    );
    assert_eq!(
        build_width(vec![[0.5, 1.0, 1.0]]).expect("reads"),
        None,
        "uniform reads as none"
    );
    let kept = build_width(vec![[0.0, 0.0, 0.0], [1.0, 2.0, 2.0]]).expect("reads");
    assert_eq!(
        kept,
        WidthProfile::new(vec![
            WidthPoint::new(0.0, 0.0, 0.0),
            WidthPoint::new(1.0, 2.0, 2.0)
        ])
    );
}
