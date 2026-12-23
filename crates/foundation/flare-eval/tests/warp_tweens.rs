//! Asset Warp in a shape tween: the pins move from their place in one keyframe to their place in
//! the next, and the shape the frame draws between them is bent by the in-between pins.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, Scene, Shape, Timeline, Tween, Warp, WarpPin,
};
use flare_eval::evaluate_frame;

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn square(warp: Option<Warp>) -> Shape {
    let path = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(10.0, 0.0)),
        PathSegment::LineTo(pt(10.0, 10.0)),
        PathSegment::LineTo(pt(0.0, 10.0)),
        PathSegment::Close,
    ];
    let shape = Shape::new(ShapeId::new(), path, Rgba8::opaque(255, 0, 0)).expect("shape");
    match warp {
        Some(warp) => shape.with_warp(warp),
        None => shape,
    }
}

/// A warp with one pin at (5, 5) that now stands at `at`.
fn pinned_at(at: (f64, f64)) -> Warp {
    Warp::new(
        vec![WarpPin::placed(pt(5.0, 5.0)).moved_to(pt(at.0, at.1))],
        16,
    )
    .expect("warp")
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

/// The warp of the one shape `frame` draws.
fn warp_at(document: &Document, scene: SceneId, frame: u32) -> Option<Warp> {
    let evaluated = evaluate_frame(document, scene, frame).expect("frame");
    let drawn = evaluated.shapes.first().expect("a shape");
    drawn.shape.warp().cloned()
}

#[test]
fn a_pin_tweens_between_its_two_keyframes() {
    let (document, scene) = tweened(
        square(Some(pinned_at((5.0, 5.0)))),
        square(Some(pinned_at((13.0, 5.0)))),
        4,
    );
    let start = warp_at(&document, scene, 0).expect("warp at the start");
    assert_eq!(start.pins()[0].at(), pt(5.0, 5.0));
    let middle = warp_at(&document, scene, 2).expect("warp in between");
    let at = middle.pins()[0].at().as_vec();
    assert!(
        (at.x - 9.0).abs() < 1e-9 && (at.y - 5.0).abs() < 1e-9,
        "{at:?}"
    );
    assert_eq!(
        middle.pins()[0].rest(),
        pt(5.0, 5.0),
        "the rest never moves"
    );
}

#[test]
fn a_warp_on_only_one_keyframe_holds_the_nearer_one() {
    let (document, scene) = tweened(square(Some(pinned_at((5.0, 5.0)))), square(None), 4);
    assert!(
        warp_at(&document, scene, 1).is_some(),
        "nearer the warped start"
    );
    assert!(
        warp_at(&document, scene, 3).is_none(),
        "nearer the straight end"
    );
}
