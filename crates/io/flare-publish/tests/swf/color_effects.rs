//! An instance's color effect is written on its placement, and a motion tween's blend of it on
//! each frame's change, so a player shows it as Flare does.

use super::*;
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{ColorEffect, FrameSpan, Instance, Layer, Symbol, Tween};
use std::num::NonZeroU32;

/// One color transform per shown frame of the main timeline: the last one written at depth so
/// far, `None` until one is.
fn colors_by_frame(parsed: &Parsed) -> Vec<Option<swf::ColorTransform>> {
    let mut current = None;
    let mut out = Vec::new();
    for tag in &parsed.tags {
        match tag {
            Tag::PlaceObject(place) if place.color_transform.is_some() => {
                current = place.color_transform;
            }
            Tag::ShowFrame => out.push(current),
            _ => {}
        }
    }
    out
}

fn fading() -> Document {
    let symbol = Symbol::new(
        SymbolId::new(),
        "Ball",
        Timeline::new(vec![layer(
            "ball",
            vec![span(
                0,
                1,
                Content::Shape(rect(0.0, 0.0, 10.0, 10.0, Rgba8::WHITE)),
            )],
        )]),
    );
    let keyed = |start: u32, duration: u32, effect: ColorEffect| {
        let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
            .with_color_effect(effect)
            .expect("valid");
        FrameSpan::new(
            start,
            NonZeroU32::new(duration).expect("nonzero"),
            Content::Instance(instance),
        )
    };
    let spans = vec![
        keyed(0, 4, ColorEffect::None).with_tween(Tween::Linear),
        keyed(4, 1, ColorEffect::Alpha(0.0)),
    ];
    let layer = Layer::new(LayerId::new(), "L", spans).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    document(20, 20, vec![scene], vec![symbol])
}

#[test]
fn a_tweened_fade_writes_the_alpha_of_each_frame_and_nothing_where_there_is_none() {
    let published = publish_swf(&fading(), &PublishOptions::default()).expect("publish");
    let colors = colors_by_frame(&parse(&published.bytes));
    assert_eq!(colors.len(), 5);
    assert_eq!(colors[0], None, "no effect, nothing written");
    let alphas: Vec<f32> = colors[1..]
        .iter()
        .map(|c| c.expect("written").a_multiply.to_f32())
        .collect();
    assert_eq!(alphas, vec![0.75, 0.5, 0.25, 0.0]);
}
