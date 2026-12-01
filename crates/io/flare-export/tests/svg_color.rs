//! The SVG export draws an instance's color effect, on its shapes and its pictures.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use base64::Engine as _;
use flare_core::{
    BitmapId, DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId,
    Transform2D,
};
use flare_document::{
    Bitmap, BitmapInstance, ColorEffect, Content, Document, FrameSpan, Instance, Layer, Scene,
    Shape, Symbol, Timeline,
};
use flare_export::svg::frame_svg;

fn one(content: Content) -> Layer {
    Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, content)],
    )
    .expect("layer")
}

#[test]
fn a_tinted_instance_writes_its_shape_and_its_picture_in_the_tint() {
    let white = Bitmap::new(BitmapId::new(), "w", 2, 2, [255u8; 16].to_vec()).expect("bitmap");
    let picture = Content::Bitmap(BitmapInstance::new(
        InstanceId::new(),
        white.id(),
        Transform2D::IDENTITY,
    ));
    let square = Shape::rect(ShapeId::new(), 0.0, 0.0, 4.0, 4.0, Rgba8::WHITE).expect("rect");
    let symbol = Symbol::new(
        SymbolId::new(),
        "S",
        Timeline::new(vec![one(picture), one(Content::Shape(square))]),
    );
    let red = ColorEffect::Tint {
        color: Rgba8::opaque(255, 0, 0),
        amount: 1.0,
    };
    let instance = Instance::new(InstanceId::new(), symbol.id(), Transform2D::IDENTITY)
        .with_color_effect(red)
        .expect("valid");
    let scene_id = SceneId::new();
    let scene = Scene::new(
        scene_id,
        "Scene",
        Timeline::new(vec![one(Content::Instance(instance))]),
    );
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![symbol],
    )
    .expect("document")
    .with_bitmaps(vec![white])
    .expect("bitmaps");
    let frame = flare_eval::evaluate_frame(&document, scene_id, 0).expect("frame");
    let svg = frame_svg(&frame, 10, 10, Rgba8::TRANSPARENT).expect("svg");
    assert!(
        svg.text.contains(r##"fill="#ff0000""##) || svg.text.contains(r##"fill="#FF0000""##),
        "{}",
        svg.text
    );
    let start = svg.text.find("base64,").expect("a picture") + "base64,".len();
    let end = start + svg.text[start..].find('"').expect("end");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&svg.text[start..end])
        .expect("base64");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("png");
    let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
    reader.next_frame(&mut pixels).expect("frame");
    assert_eq!(&pixels[..4], &[255, 0, 0, 255], "the picture is tinted red");
}
