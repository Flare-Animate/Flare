//! An instance's color effect changes the colors of everything it draws, nested symbols combine
//! their effects, and a motion tween blends the effect from one keyframe to the next.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId, Transform2D,
};
use flare_document::{
    ColorEffect, Content, Document, FrameSpan, Instance, Layer, Scene, Shape, Stroke, Symbol,
    Timeline, Tween,
};
use flare_eval::{LevelContent, evaluate_frame, evaluate_level};

const GREY: Rgba8 = Rgba8::opaque(100, 100, 100);
const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

fn span(start: u32, duration: u32, content: Content) -> FrameSpan {
    FrameSpan::new(start, NonZeroU32::new(duration).expect("nonzero"), content)
}

fn layer(spans: Vec<FrameSpan>) -> Layer {
    Layer::new(LayerId::new(), "L", spans).expect("layer")
}

fn instance(symbol: SymbolId, effect: ColorEffect) -> Content {
    Content::Instance(
        Instance::new(InstanceId::new(), symbol, Transform2D::IDENTITY)
            .with_color_effect(effect)
            .expect("valid effect"),
    )
}

/// A grey square with a grey outline in a symbol.
fn square() -> Symbol {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, GREY)
        .expect("rect")
        .with_stroke(Stroke::new(1.0, GREY).expect("stroke"));
    Symbol::new(
        SymbolId::new(),
        "Square",
        Timeline::new(vec![layer(vec![span(0, 1, Content::Shape(shape))])]),
    )
}

fn document(scene_layers: Vec<Layer>, symbols: Vec<Symbol>) -> (Document, SceneId) {
    let id = SceneId::new();
    let scene = Scene::new(id, "Scene", Timeline::new(scene_layers));
    let rate = FrameRate::new(24, 1).expect("rate");
    (
        Document::new(DocumentId::new(), rate, vec![scene], symbols).expect("document"),
        id,
    )
}

fn fill_and_stroke(document: &Document, scene: SceneId, frame: u32) -> (Rgba8, Rgba8) {
    let frame = evaluate_frame(document, scene, frame).expect("frame");
    let drawn = &frame.shapes[0];
    (
        drawn.shape.fill(),
        drawn.shape.stroke().expect("stroke").color(),
    )
}

#[test]
fn a_tinted_instance_draws_its_fill_and_stroke_in_the_tint_and_keeps_the_shape_id() {
    let symbol = square();
    let (sid, shape_id) = (symbol.id(), {
        let Content::Shape(shape) = symbol.timeline().layers()[0].spans()[0].content() else {
            panic!("shape")
        };
        shape.id()
    });
    let tint = ColorEffect::Tint {
        color: RED,
        amount: 1.0,
    };
    let (doc, scene) = document(
        vec![layer(vec![span(0, 1, instance(sid, tint))])],
        vec![symbol],
    );
    assert_eq!(fill_and_stroke(&doc, scene, 0), (RED, RED));
    let frame = evaluate_frame(&doc, scene, 0).expect("frame");
    assert_eq!(
        frame.shapes[0].shape.id(),
        shape_id,
        "still picked as itself"
    );
    assert_ne!(
        frame.shapes[0].phase, 0,
        "another picture from the plain one"
    );
}

#[test]
fn an_instance_without_an_effect_draws_the_symbol_as_it_is() {
    let symbol = square();
    let sid = symbol.id();
    let (doc, scene) = document(
        vec![layer(vec![span(0, 1, instance(sid, ColorEffect::None))])],
        vec![symbol],
    );
    assert_eq!(fill_and_stroke(&doc, scene, 0), (GREY, GREY));
    let frame = evaluate_frame(&doc, scene, 0).expect("frame");
    assert_eq!(frame.shapes[0].phase, 0);
}

#[test]
fn nested_instances_combine_their_effects_inner_first() {
    let inner = square();
    let inner_id = inner.id();
    let half_red = ColorEffect::Tint {
        color: RED,
        amount: 0.5,
    };
    let outer = Symbol::new(
        SymbolId::new(),
        "Outer",
        Timeline::new(vec![layer(vec![span(0, 1, instance(inner_id, half_red))])]),
    );
    let outer_id = outer.id();
    let (doc, scene) = document(
        vec![layer(vec![span(
            0,
            1,
            instance(outer_id, ColorEffect::Alpha(0.5)),
        )])],
        vec![inner, outer],
    );
    let (fill, _) = fill_and_stroke(&doc, scene, 0);
    // Half red over grey, then half as opaque.
    assert_eq!(fill, Rgba8::new(178, 50, 50, 128));
}

/// A motion tween over four frames from no effect to full red tint, then a fading one.
fn tweening(ease: i8) -> (Document, SceneId) {
    let symbol = square();
    let sid = symbol.id();
    let red = ColorEffect::Tint {
        color: RED,
        amount: 1.0,
    };
    let spans = vec![
        span(0, 4, instance(sid, ColorEffect::None))
            .with_tween(Tween::Linear)
            .with_ease(ease),
        span(4, 1, instance(sid, red)),
    ];
    document(vec![layer(spans)], vec![symbol])
}

#[test]
fn a_motion_tween_blends_the_color_effect_frame_by_frame() {
    let (doc, scene) = tweening(0);
    let fills: Vec<Rgba8> = (0..=4).map(|f| fill_and_stroke(&doc, scene, f).0).collect();
    assert_eq!(fills[0], GREY);
    assert_eq!(fills[2], Rgba8::opaque(178, 50, 50), "half way");
    assert_eq!(fills[4], RED);
    for pair in fills.windows(2) {
        assert!(pair[1].r > pair[0].r && pair[1].g < pair[0].g, "{fills:?}");
    }
}

#[test]
fn the_color_eases_with_the_motion() {
    let (even, scene) = tweening(0);
    let (slow_start, slow_scene) = tweening(-100);
    let at_one = |doc: &Document, scene| fill_and_stroke(doc, scene, 1).0.r;
    assert!(at_one(&slow_start, slow_scene) < at_one(&even, scene));
}

#[test]
fn a_held_keyframe_keeps_its_own_effect() {
    let symbol = square();
    let sid = symbol.id();
    let spans = vec![
        span(0, 4, instance(sid, ColorEffect::Brightness(-1.0))),
        span(4, 1, instance(sid, ColorEffect::None)),
    ];
    let (doc, scene) = document(vec![layer(spans)], vec![symbol]);
    assert_eq!(fill_and_stroke(&doc, scene, 3).0, Rgba8::opaque(0, 0, 0));
    assert_eq!(fill_and_stroke(&doc, scene, 4).0, GREY);
}

#[test]
fn a_level_gives_each_instance_its_own_tweened_color_for_a_publisher() {
    let (doc, scene) = tweening(0);
    let timeline = doc.scenes()[0].timeline();
    assert_eq!(doc.scenes()[0].id(), scene);
    let level = evaluate_level(&doc, timeline, 2).expect("level");
    let LevelContent::Instance { color, .. } = &level.items[0].content else {
        panic!("instance");
    };
    let half = ColorEffect::Tint {
        color: RED,
        amount: 0.5,
    }
    .transform();
    assert_eq!(*color, half);
}

#[test]
fn a_frame_with_another_color_has_another_signature() {
    let (doc, scene) = tweening(0);
    let a = evaluate_frame(&doc, scene, 1).expect("frame").signature();
    let b = evaluate_frame(&doc, scene, 2).expect("frame").signature();
    assert_ne!(a, b);
}
