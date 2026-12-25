#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_commands::apply_all;
use flare_core::{DocumentId, FrameRate, LayerId, ShapeId};
use flare_document::{Content, Deformer, FrameSpan, Grid, Layer, Scene, Shape, Stage, Timeline};
use flare_fx::{EffectGraph, EffectKind, Value};
use flare_render::Image;

use super::*;

const RED: Rgba8 = Rgba8::opaque(255, 0, 0);

fn rect_at(start: u32, duration: u32, x: f64) -> FrameSpan {
    let shape = Shape::rect(ShapeId::new(), x, 20.0, 20.0, 10.0, RED).expect("rect");
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Shape(shape),
    )
}

/// A hard black shadow 8 to the right: it shows where the layer draws nothing.
fn shadow() -> EffectGraph {
    let (graph, node) = EffectGraph::new()
        .append(EffectKind::DropShadow)
        .expect("add");
    [
        ("distance", 8.0),
        ("angle", 0.0),
        ("blur", 0.0),
        ("opacity", 100.0),
    ]
    .into_iter()
    .try_fold(graph, |g, (name, v)| {
        g.set_value(node, name, Value::Number(v))
    })
    .expect("set")
}

/// A 100 by 60 stage with the one layer.
fn document(layer: Layer) -> (Document, SceneId, LayerId) {
    let id = layer.id();
    let scene = SceneId::new();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_stage(Stage::new(100, 60, Rgba8::WHITE).expect("stage"));
    (document, scene, id)
}

fn applied(document: &Document, commands: Vec<Command>) -> Document {
    apply_all(document, commands)
        .expect("valid")
        .expect("changed")
}

fn draw(document: &Document, scene: SceneId, frame: u32) -> Image {
    let evaluated = flare_eval::evaluate_frame(document, scene, frame).expect("eval");
    flare_render::render(&evaluated, 100, 60, Rgba8::WHITE).expect("render")
}

fn spans(document: &Document) -> Vec<FrameSpan> {
    document.scenes()[0].timeline().layers()[0].spans().to_vec()
}

fn target(layer: LayerId, first: u32, last: u32) -> Vec<FreezeTarget> {
    vec![FreezeTarget { layer, first, last }]
}

#[test]
fn a_layer_with_effects_freezes_into_a_picture_that_looks_the_same_and_unfreezes_back() {
    let layer = Layer::new(
        LayerId::new(),
        "Ink",
        vec![rect_at(0, 3, 10.0), rect_at(3, 2, 50.0)],
    )
    .expect("layer")
    .with_effects(Some(shadow()));
    let (doc, scene, id) = document(layer);
    let before = draw(&doc, scene, 1);
    let commands = freeze_effects(&doc, scene, &target(id, 1, 1), 1, "Frozen").expect("freeze");
    let frozen = applied(&doc, commands);
    let now = spans(&frozen);
    assert_eq!(now.len(), 2, "a held drawing is one frozen keyframe");
    assert!(matches!(now[0].content(), Content::Bitmap(_)));
    assert_eq!(now[0].duration().get(), 3);
    let kept = now[0].frozen().expect("frozen");
    assert!(kept.effects_drawn());
    assert_eq!(kept.original(), &spans(&doc)[..1]);
    assert!(now[1].frozen().is_none(), "the keyframe not selected stays");
    assert_eq!(frozen.bitmaps().len(), 1);
    let after = draw(&frozen, scene, 1);
    // The rectangle, its shadow (drawn once, not shadowed again) and the paper beside them.
    for (x, y) in [(20, 25), (35, 25), (5, 25), (45, 25)] {
        assert_eq!(after.pixel(x, y), before.pixel(x, y), "at ({x}, {y})");
    }

    let commands = unfreeze_effects(&frozen, scene, &target(id, 2, 2)).expect("unfreeze");
    let thawed = applied(&frozen, commands);
    assert_eq!(
        spans(&thawed),
        spans(&doc),
        "the keyframes are back as they were"
    );
    assert!(thawed.bitmaps().is_empty(), "the picture leaves with them");
}

#[test]
fn a_bent_keyframe_freezes_into_bent_shapes_with_no_deformer() {
    let grid = Deformer::Grid(
        Grid::new(
            glamx::DVec2::new(10.0, 20.0),
            glamx::DVec2::new(30.0, 30.0),
            3,
            3,
        )
        .expect("grid"),
    );
    let bulge = grid.moved(1, glamx::DVec2::new(20.0, 5.0)).expect("moved");
    let layer = Layer::new(
        LayerId::new(),
        "Ink",
        vec![rect_at(0, 2, 10.0).with_deformer(Some(bulge))],
    )
    .expect("layer");
    let (doc, scene, id) = document(layer);
    let before = draw(&doc, scene, 0);
    let commands = freeze_effects(&doc, scene, &target(id, 0, 0), 1, "Frozen").expect("freeze");
    let frozen = applied(&doc, commands);
    let now = spans(&frozen);
    assert_eq!(now.len(), 1);
    assert!(now[0].deformer().is_none());
    assert!(
        matches!(now[0].content(), Content::Shape(_)),
        "still vector"
    );
    assert!(!now[0].frozen().expect("frozen").effects_drawn());
    assert!(frozen.bitmaps().is_empty());
    let after = draw(&frozen, scene, 0);
    for (x, y) in [(20, 8), (20, 25), (5, 25)] {
        assert_eq!(after.pixel(x, y), before.pixel(x, y), "at ({x}, {y})");
    }
}

#[test]
fn a_tween_freezes_into_a_keyframe_for_each_frame() {
    let tween = rect_at(0, 3, 10.0)
        .with_tween(flare_document::Tween::Shape)
        .with_deformer(None);
    let grid = Deformer::Grid(
        Grid::new(
            glamx::DVec2::new(0.0, 0.0),
            glamx::DVec2::new(100.0, 60.0),
            3,
            3,
        )
        .expect("grid"),
    );
    let pulled = grid.moved(4, glamx::DVec2::new(60.0, 30.0)).expect("moved");
    let layer = Layer::new(
        LayerId::new(),
        "Ink",
        vec![tween, rect_at(3, 1, 50.0).with_deformer(Some(pulled))],
    )
    .expect("layer");
    let (doc, scene, id) = document(layer);
    // Only the last keyframe is chosen, but the tween leading into it goes too.
    let commands = freeze_effects(&doc, scene, &target(id, 3, 3), 1, "Frozen").expect("freeze");
    let frozen = applied(&doc, commands);
    let now = spans(&frozen);
    assert_eq!(now.len(), 4, "{now:?}");
    assert!(now.iter().all(|s| s.frozen().is_some()));
    assert!(now.iter().all(|s| s.tween() == flare_document::Tween::None));
    let commands = unfreeze_effects(&frozen, scene, &target(id, 0, 0)).expect("unfreeze");
    let thawed = applied(&frozen, commands);
    let back = spans(&thawed);
    assert_eq!(back[0], spans(&doc)[0], "the tween is back");
    assert_eq!(
        back[1].frozen().map(|f| f.is_first()),
        Some(true),
        "the other run stays"
    );
}

#[test]
fn nothing_to_freeze_and_a_locked_layer_are_refused() {
    let layer = Layer::new(LayerId::new(), "Ink", vec![rect_at(0, 3, 10.0)]).expect("layer");
    let (doc, scene, id) = document(layer.clone());
    assert_eq!(
        freeze_effects(&doc, scene, &target(id, 0, 2), 1, "F"),
        Err(FreezeError::NothingToFreeze)
    );
    assert_eq!(
        unfreeze_effects(&doc, scene, &target(id, 0, 2)),
        Err(FreezeError::NothingToUnfreeze)
    );
    let locked = layer.with_effects(Some(shadow())).with_locked(true);
    let (doc, scene, id) = document(locked);
    assert_eq!(
        freeze_effects(&doc, scene, &target(id, 0, 0), 1, "F"),
        Err(FreezeError::Locked("Ink".into()))
    );
    assert!(freeze_effects(&doc, scene, &target(id, 0, 0), 9, "F").is_err());
}
