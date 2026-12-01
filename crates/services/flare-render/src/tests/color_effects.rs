//! An instance's color effect is drawn: on its shapes, its gradients and the pictures in it.

use super::*;
use flare_core::BitmapId;
use flare_document::{Bitmap, BitmapInstance, ColorEffect};

fn symbol_of(content: Content) -> Symbol {
    Symbol::new(
        SymbolId::new(),
        "S",
        Timeline::new(vec![
            Layer::new(LayerId::new(), "L", vec![span(content)]).expect("layer"),
        ]),
    )
}

fn instance_of(symbol: &Symbol, effect: ColorEffect) -> FrameSpan {
    let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
        .with_color_effect(effect)
        .expect("valid");
    span(Content::Instance(instance))
}

#[test]
fn a_shape_in_a_darkened_instance_is_drawn_darker() {
    let symbol = symbol_of(rect(0.0, 0.0, 20.0, 20.0, RED));
    let dark = instance_of(&symbol, ColorEffect::Brightness(-0.5));
    let (doc, id) = scene_with(vec![dark], vec![symbol]);
    assert_eq!(
        draw(&doc, id, Rgba8::WHITE).pixel(10, 10),
        Some(Rgba8::opaque(128, 0, 0))
    );
}

#[test]
fn an_instance_at_no_alpha_shows_what_is_behind_it() {
    let symbol = symbol_of(rect(0.0, 0.0, 20.0, 20.0, RED));
    let gone = instance_of(&symbol, ColorEffect::Alpha(0.0));
    let (doc, id) = scene_with(vec![gone], vec![symbol]);
    assert_eq!(
        draw(&doc, id, Rgba8::WHITE).pixel(10, 10),
        Some(Rgba8::WHITE)
    );
}

#[test]
fn a_gradient_takes_the_tint_at_both_ends() {
    let symbol = symbol_of(Content::Shape(gradient_rect(20.0, 20.0)));
    let green = ColorEffect::Tint {
        color: Rgba8::opaque(0, 255, 0),
        amount: 1.0,
    };
    let tinted = instance_of(&symbol, green);
    let (doc, id) = scene_with(vec![tinted], vec![symbol]);
    let image = draw(&doc, id, Rgba8::WHITE);
    for x in [1, 18] {
        assert_eq!(image.pixel(x, 10), Some(Rgba8::opaque(0, 255, 0)), "x {x}");
    }
}

#[test]
fn a_picture_in_a_tinted_instance_is_drawn_in_the_tint() {
    let pixels = [0u8, 0, 255, 255].repeat(400);
    let blue = Bitmap::new(BitmapId::new(), "b", 20, 20, pixels).expect("bitmap");
    let picture = Content::Bitmap(BitmapInstance::new(
        InstanceId::new(),
        blue.id(),
        Transform2D::IDENTITY,
    ));
    let symbol = symbol_of(picture);
    let red = ColorEffect::Tint {
        color: RED,
        amount: 1.0,
    };
    let tinted = instance_of(&symbol, red);
    let (doc, id) = scene_with(vec![tinted], vec![symbol]);
    let doc = doc.with_bitmaps(vec![blue]).expect("bitmaps");
    assert_eq!(draw(&doc, id, Rgba8::WHITE).pixel(10, 10), Some(RED));
}
