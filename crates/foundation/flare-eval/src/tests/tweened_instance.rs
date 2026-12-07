//! What a motion tween shows of an instance part of the way along: the pose a keyframe made
//! there keeps.

use super::*;
use flare_document::ColorEffect;

fn layer_of(doc: &Document, id: SceneId) -> &Layer {
    &doc.scenes()
        .iter()
        .find(|s| s.id() == id)
        .expect("scene")
        .timeline()
        .layers()[0]
}

fn first_instance(layer: &Layer) -> &Instance {
    match layer.spans()[0].content() {
        Content::Instance(instance) => instance,
        other => panic!("not an instance: {other:?}"),
    }
}

#[test]
fn part_of_the_way_is_what_the_evaluator_draws_there() {
    let (doc, id) = tween_scene(at(0.0), at(100.0));
    let layer = layer_of(&doc, id);
    let instance = first_instance(layer);
    for frame in [0, 3, 5, 9] {
        let (matrix, color) = tweened_instance(layer, frame, instance).expect("blends");
        let drawn = evaluate(&doc, id, frame).expect("eval")[0].transform;
        assert!(
            (matrix.translation - drawn.translation).length() < 1e-9,
            "frame {frame}"
        );
        assert_eq!(color, ColorEffect::None);
    }
}

#[test]
fn with_nothing_to_tween_to_the_keyframe_is_its_own() {
    let art = SymbolId::new();
    let lone = span(0, 10, art, at(40.0)).with_tween(Tween::Linear);
    let (doc, id) = document(
        timeline(vec![vec![lone]]),
        vec![Symbol::new(art, "Art", Timeline::default())],
    );
    let layer = layer_of(&doc, id);
    let (matrix, _) = tweened_instance(layer, 6, first_instance(layer)).expect("holds");
    assert_eq!(matrix.translation, DVec2::new(40.0, 0.0));
}

#[test]
fn the_color_effect_blends_as_far_as_the_motion() {
    let art = SymbolId::new();
    let faded = |x, alpha| {
        let instance = Instance::new(InstanceId::new(), art, at(x))
            .with_color_effect(ColorEffect::Alpha(alpha))
            .expect("valid");
        Content::Instance(instance)
    };
    let ten = NonZeroU32::new(10).expect("nonzero");
    let spans = vec![
        FrameSpan::new(0, ten, faded(0.0, 0.0)).with_tween(Tween::Linear),
        FrameSpan::new(10, ten, faded(100.0, 1.0)),
    ];
    let (doc, id) = document(
        timeline(vec![spans]),
        vec![Symbol::new(art, "Art", Timeline::default())],
    );
    let layer = layer_of(&doc, id);
    let (matrix, color) = tweened_instance(layer, 5, first_instance(layer)).expect("blends");
    assert_eq!(matrix.translation, DVec2::new(50.0, 0.0));
    assert_eq!(color, ColorEffect::Alpha(0.5));
}
