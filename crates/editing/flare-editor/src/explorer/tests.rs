#![allow(clippy::expect_used)]

use super::*;
use flare_core::{DocumentId, FrameRate, InstanceId, Rgba8, SceneId, ShapeId, Transform2D};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, Scene, Shape, Symbol, Timeline,
};
use std::num::NonZeroU32;

fn span(start: u32, duration: u32, content: Content) -> FrameSpan {
    FrameSpan::new(start, NonZeroU32::new(duration).expect("nz"), content)
}

fn rect() -> Content {
    Content::Shape(
        Shape::rect(ShapeId::new(), 0.0, 0.0, 4.0, 4.0, Rgba8::opaque(0, 0, 0)).expect("rect"),
    )
}

fn instance(symbol: SymbolId) -> Content {
    Content::Instance(Instance::new(
        InstanceId::new(),
        symbol,
        Transform2D::IDENTITY,
    ))
}

/// Scene "Main" with layer "Art" (a shape at 0, an instance of "Ball" at 2) and layer "Sound
/// Track" (empty), and a symbol "Ball" used once in the scene and once inside another symbol.
fn movie() -> Document {
    let ball = SymbolId::new();
    let other = SymbolId::new();
    let ball_symbol = Symbol::new(ball, "Ball", Timeline::new(vec![]));
    let inner = Layer::new(
        flare_core::LayerId::new(),
        "Inner",
        vec![span(0, 2, instance(ball))],
    )
    .expect("layer");
    let other_symbol = Symbol::new(other, "Wrapper", Timeline::new(vec![inner]));
    let art = Layer::new(
        flare_core::LayerId::new(),
        "Art",
        vec![span(0, 2, rect()), span(2, 3, instance(ball))],
    )
    .expect("art");
    let track = Layer::new(flare_core::LayerId::new(), "Sound Track", vec![]).expect("track");
    let scene = Scene::new(SceneId::new(), "Main", Timeline::new(vec![art, track]));
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![ball_symbol, other_symbol],
    )
    .expect("document")
}

#[test]
fn the_outline_lists_scenes_layers_keyframes_and_elements_in_order() {
    let tree = outline(&movie());
    assert_eq!(tree.scenes.len(), 1);
    let scene = &tree.scenes[0];
    assert_eq!((scene.index, scene.name.as_str()), (0, "Main"));
    let names: Vec<&str> = scene.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Art", "Sound Track"]);
    let keys = &scene.layers[0].keyframes;
    assert_eq!(
        keys.iter()
            .map(|k| (k.start, k.duration))
            .collect::<Vec<_>>(),
        [(0, 2), (2, 3)]
    );
    assert_eq!(keys[0].elements[0].kind, ElementKind::Shape);
    assert!(matches!(keys[1].elements[0].kind, ElementKind::Instance(_)));
    assert!(scene.layers[1].keyframes.is_empty());
}

#[test]
fn the_symbols_list_how_many_instances_use_each() {
    let tree = outline(&movie());
    let uses = |name: &str| tree.symbols.iter().find(|s| s.name == name).map(|s| s.uses);
    assert_eq!(uses("Ball"), Some(2), "one in the scene, one in Wrapper");
    assert_eq!(uses("Wrapper"), Some(0));
    assert_eq!(tree.symbols.len(), 2);
}

#[test]
fn a_filter_keeps_the_rows_that_lead_to_a_match_and_nothing_else() {
    let tree = outline(&movie());
    let balls = tree.filtered("ball");
    let scene = &balls.scenes[0];
    assert_eq!(
        scene.layers.len(),
        1,
        "the Sound Track has nothing to do with Ball"
    );
    assert_eq!(scene.layers[0].name, "Art");
    assert_eq!(
        scene.layers[0].keyframes.len(),
        1,
        "only the keyframe with the instance"
    );
    assert_eq!(scene.layers[0].keyframes[0].start, 2);
    assert_eq!(
        balls
            .symbols
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["Ball"]
    );
}

#[test]
fn a_layer_name_or_an_empty_query_and_a_miss_are_handled() {
    let tree = outline(&movie());
    assert_eq!(tree.filtered(""), tree);
    let layer = tree.filtered("track");
    assert_eq!(
        layer.scenes[0]
            .layers
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        ["Sound Track"]
    );
    let miss = tree.filtered("nothing like this");
    assert!(miss.scenes.is_empty() && miss.symbols.is_empty());
}
