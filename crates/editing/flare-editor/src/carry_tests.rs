#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_commands::apply_all;
use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, Transform2D,
};
use flare_document::{Bitmap, Instance, Scene, Shape, Symbol};

use super::*;

fn square() -> Content {
    Content::Shape(Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, Rgba8::WHITE).expect("rect"))
}

fn one_frame(content: Content) -> FrameSpan {
    FrameSpan::new(0, NonZeroU32::MIN, content)
}

fn symbol(id: SymbolId, name: &str, content: Content) -> Symbol {
    Symbol::new(
        id,
        name,
        Timeline::new(vec![
            Layer::new(LayerId::new(), "L", vec![one_frame(content)]).expect("layer"),
        ]),
    )
}

fn document(symbols: Vec<Symbol>) -> Document {
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(
            SceneId::new(),
            "Scene 1",
            Timeline::new(vec![
                Layer::new(LayerId::new(), "Layer 1", vec![one_frame(square())]).expect("layer"),
            ]),
        )],
        symbols,
    )
    .expect("document")
}

fn instance_of(symbol: SymbolId) -> Content {
    Content::Instance(Instance::new(
        InstanceId::new(),
        symbol,
        Transform2D::IDENTITY,
    ))
}

#[test]
fn a_symbol_pasted_into_another_document_brings_the_symbols_inside_it_first() {
    let (arm, body) = (SymbolId::new(), SymbolId::new());
    let source = document(vec![
        symbol(arm, "Arm", square()),
        symbol(body, "Body", instance_of(arm)),
    ]);
    let target = document(vec![]);
    let pasted = instance_of(body);
    let carried = carry(&target, &source, [&pasted], []);
    let added: Vec<SymbolId> = carried
        .commands
        .iter()
        .filter_map(|c| match c {
            Command::AddSymbol(s) => Some(s.id()),
            _ => None,
        })
        .collect();
    assert_eq!(
        added,
        vec![arm, body],
        "the arm before the body that shows it"
    );
    let done = apply_all(&target, carried.commands)
        .expect("valid")
        .expect("changed");
    assert!(done.symbol(body).is_some() && done.symbol(arm).is_some());
}

#[test]
fn nothing_is_brought_when_the_target_has_it_and_a_clashing_name_is_numbered() {
    let ball = SymbolId::new();
    let source = document(vec![symbol(ball, "Ball", square())]);
    let pasted = instance_of(ball);
    // Pasted back where it was copied: nothing to bring.
    assert!(carry(&source, &source, [&pasted], []).is_empty());
    // Another document with its own "Ball": the one brought is "Ball 2".
    let target = document(vec![symbol(SymbolId::new(), "Ball", square())]);
    let carried = carry(&target, &source, [&pasted], []);
    let Some(Command::AddSymbol(brought)) = carried.commands.first() else {
        panic!("the symbol is brought");
    };
    assert_eq!(brought.name(), "Ball 2");
}

#[test]
fn a_picture_the_target_has_is_shared_and_the_art_points_at_it() {
    let rgba = vec![255; 4 * 4 * 4];
    let here = Bitmap::new(BitmapId::new(), "p", 4, 4, rgba.clone()).expect("bitmap");
    let theirs = Bitmap::new(BitmapId::new(), "p", 4, 4, rgba).expect("bitmap");
    let target = document(vec![])
        .with_bitmaps(vec![here.clone()])
        .expect("bitmaps");
    let source = document(vec![])
        .with_bitmaps(vec![theirs.clone()])
        .expect("bitmaps");
    let pasted = Content::Bitmap(BitmapInstance::new(
        InstanceId::new(),
        theirs.id(),
        Transform2D::IDENTITY,
    ));
    let carried = carry(&target, &source, [&pasted], []);
    assert!(carried.commands.is_empty(), "no second copy of the picture");
    let Content::Bitmap(placed) = rebind_content(&pasted, &carried.same_picture) else {
        panic!("a picture");
    };
    assert_eq!(placed.bitmap(), here.id());
    // A picture the target lacks is brought.
    let carried = carry(&document(vec![]), &source, [&pasted], []);
    assert!(matches!(
        carried.commands.as_slice(),
        [Command::AddBitmap(b)] if b.id() == theirs.id()
    ));
}
