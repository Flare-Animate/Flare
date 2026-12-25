//! A variable-width stroke in a shape tween: its width points blend from one keyframe's profile to
//! the next, so a stroke can taper in over a tween, and a stroke that is uniform in one keyframe
//! starts or ends at its nominal width.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, ProfilePreset, Scene, Shape, Stroke,
    Timeline, Tween, WidthProfile,
};
use flare_eval::evaluate_frame;

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn line(profile: Option<WidthProfile>) -> Shape {
    let path = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(100.0, 0.0)),
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::opaque(0, 0, 0))
        .expect("shape")
        .with_stroke(Stroke::new(4.0, Rgba8::opaque(0, 0, 0)).expect("stroke"));
    match profile {
        Some(profile) => shape.with_width(profile),
        None => shape,
    }
}

fn tweened(a: Shape, b: Shape, duration: u32) -> (Document, SceneId) {
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![
            FrameSpan::new(0, NonZeroU32::new(duration).expect("nz"), Content::Shape(a))
                .with_tween(Tween::Shape),
            FrameSpan::new(duration, NonZeroU32::MIN, Content::Shape(b)),
        ],
    )
    .expect("layer");
    let scene = SceneId::new();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document");
    (document, scene)
}

fn width_at(document: &Document, scene: SceneId, frame: u32) -> Option<WidthProfile> {
    let evaluated = evaluate_frame(document, scene, frame).expect("frame");
    evaluated
        .shapes
        .first()
        .expect("a shape")
        .shape
        .width()
        .cloned()
}

#[test]
fn a_profile_blends_between_its_two_keyframes() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    let bulge = ProfilePreset::Bulge.profile().expect("a profile");
    let (document, scene) = tweened(line(Some(taper.clone())), line(Some(bulge.clone())), 4);
    assert_eq!(
        width_at(&document, scene, 0),
        Some(taper),
        "the first keyframe's profile"
    );
    let middle = width_at(&document, scene, 2).expect("a profile in between");
    for s in [0.2f32, 0.5, 0.8] {
        let want = (ProfilePreset::TaperBoth.profile().expect("p").at(s).0
            + ProfilePreset::Bulge.profile().expect("p").at(s).0)
            / 2.0;
        assert!(
            (middle.at(s).0 - want).abs() < 1e-3,
            "at {s}: {:?} vs {want}",
            middle.at(s)
        );
    }
}

#[test]
fn a_uniform_keyframe_tweens_in_from_nominal_width() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    let (document, scene) = tweened(line(None), line(Some(taper)), 4);
    assert_eq!(width_at(&document, scene, 0), None, "uniform at the start");
    let halfway = width_at(&document, scene, 2).expect("a profile partway");
    // Halfway, a zero-width end is half of nominal, and the peak (nominal in both) stays nominal.
    assert!(
        (halfway.at(0.0).0 - 0.5).abs() < 1e-3,
        "half of the taper's end: {:?}",
        halfway.at(0.0)
    );
    assert!(
        (halfway.at(0.5).0 - 1.0).abs() < 1e-3,
        "nominal at the peak: {:?}",
        halfway.at(0.5)
    );
}
