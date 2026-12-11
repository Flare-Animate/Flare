//! Fills beyond a plain two-colour gradient through a shape tween and a colour effect: a radial
//! gradient with stops keeps its kind and stops, and a picture fill is kept, not dropped.
#![allow(clippy::expect_used)]

use flare_core::{BitmapId, DocumentPoint, Rgba8, ShapeId, Transform2D};
use flare_document::{
    BitmapFill, Gradient, GradientKind, GradientStop, PathSegment, Shape, Spread,
};
use flare_eval::{evaluate_frame, morph};

fn pt(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn square(size: f64, fill: Rgba8) -> Shape {
    let path = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(size, 0.0)),
        PathSegment::LineTo(pt(size, size)),
        PathSegment::LineTo(pt(0.0, size)),
        PathSegment::Close,
    ];
    Shape::new(ShapeId::new(), path, fill).expect("shape")
}

fn radial(end_x: f64, stops: &[(f64, Rgba8)]) -> Gradient {
    let stops: Vec<GradientStop> = stops
        .iter()
        .map(|(offset, color)| GradientStop::new(*offset, *color).expect("stop"))
        .collect();
    Gradient::new(
        GradientKind::Radial,
        pt(10.0, 10.0),
        pt(end_x, 10.0),
        Spread::Repeat,
        &stops,
    )
    .expect("gradient")
}

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);
const GREEN: Rgba8 = Rgba8::opaque(0, 255, 0);
const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

#[test]
fn two_radial_gradients_with_three_stops_blend_stop_by_stop() {
    let a = square(20.0, Rgba8::WHITE)
        .with_gradient(radial(20.0, &[(0.0, RED), (0.5, GREEN), (1.0, BLUE)]));
    let b = square(20.0, Rgba8::WHITE)
        .with_gradient(radial(40.0, &[(0.0, BLUE), (0.5, GREEN), (1.0, RED)]));
    let middle = morph(&a, &b, 0.5).expect("morph");
    let g = middle.gradient().expect("a gradient");
    assert_eq!(g.kind(), GradientKind::Radial, "the kind is kept");
    assert_eq!(g.spread(), Spread::Repeat, "the spread is kept");
    assert_eq!(g.stops().len(), 3, "the stops are kept");
    assert_eq!(g.to().as_vec().x, 30.0, "the radius blends");
    assert_eq!(
        g.stops()[0].color(),
        Rgba8::opaque(128, 0, 128),
        "the first stops are half way"
    );
}

#[test]
fn a_gradient_against_one_with_other_stops_takes_the_nearer_stops() {
    let a = square(20.0, Rgba8::WHITE).with_gradient(radial(20.0, &[(0.0, RED), (1.0, BLUE)]));
    let b = square(20.0, Rgba8::WHITE)
        .with_gradient(radial(20.0, &[(0.0, RED), (0.3, GREEN), (1.0, BLUE)]));
    let near_a = morph(&a, &b, 0.2).expect("morph");
    assert_eq!(near_a.gradient().expect("gradient").stops().len(), 2);
    let near_b = morph(&a, &b, 0.8).expect("morph");
    assert_eq!(near_b.gradient().expect("gradient").stops().len(), 3);
}

#[test]
fn a_colour_effect_keeps_a_radial_gradients_kind_stops_and_a_picture_fill() {
    use flare_core::{DocumentId, FrameRate, InstanceId, LayerId, SceneId, SymbolId};
    use flare_document::{
        ColorEffect, Content, Document, FrameSpan, Instance, Layer, Scene, Symbol, Timeline,
    };
    use std::num::NonZeroU32;
    let span = |content| FrameSpan::new(0, NonZeroU32::new(1).expect("nonzero"), content);
    let picture =
        BitmapFill::new(BitmapId::new(), Transform2D::IDENTITY, true, false).expect("fill");
    let gradient_shape =
        square(20.0, RED).with_gradient(radial(20.0, &[(0.0, RED), (0.5, GREEN), (1.0, BLUE)]));
    let picture_shape = square(20.0, RED).with_bitmap_fill(picture);
    let art = SymbolId::new();
    let symbol = Symbol::new(
        art,
        "Art",
        Timeline::new(vec![
            Layer::new(
                LayerId::new(),
                "A",
                vec![span(Content::Shape(gradient_shape))],
            )
            .expect("layer"),
            Layer::new(
                LayerId::new(),
                "B",
                vec![span(Content::Shape(picture_shape))],
            )
            .expect("layer"),
        ]),
    );
    let tint = ColorEffect::Tint {
        color: Rgba8::opaque(0, 0, 255),
        amount: 1.0,
    };
    let instance = Instance::new(InstanceId::new(), art, Transform2D::IDENTITY)
        .with_color_effect(tint)
        .expect("effect");
    let scene = SceneId::new();
    let scene_value = Scene::new(
        scene,
        "S",
        Timeline::new(vec![
            Layer::new(LayerId::new(), "L", vec![span(Content::Instance(instance))])
                .expect("layer"),
        ]),
    );
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene_value],
        vec![symbol],
    )
    .expect("document");
    let frame = evaluate_frame(&document, scene, 0).expect("frame");
    let radial_drawn = frame
        .shapes
        .iter()
        .find(|d| d.shape.gradient().is_some())
        .expect("gradient shape");
    let gradient = radial_drawn.shape.gradient().expect("gradient");
    assert_eq!(
        (gradient.kind(), gradient.stops().len()),
        (GradientKind::Radial, 3),
        "kind and stops kept"
    );
    assert_eq!(
        gradient.stops()[0].color(),
        Rgba8::opaque(0, 0, 255),
        "tinted"
    );
    let picture_drawn = frame
        .shapes
        .iter()
        .find(|d| d.shape.bitmap_fill().is_some())
        .expect("picture shape");
    assert_eq!(
        picture_drawn.shape.bitmap_fill(),
        Some(picture),
        "the picture is not dropped"
    );
}
