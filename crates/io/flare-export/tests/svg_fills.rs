//! The SVG export writes radial and multi-stop gradients, their spread, and bitmap fills (tiled
//! as a pattern, or one picture clipped to the shape), so the file shows what the renderer does.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{
    BitmapId, DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId, Transform2D,
};
use flare_document::{
    Bitmap, BitmapFill, Content, Document, FrameSpan, Gradient, GradientKind, GradientStop, Layer,
    Scene, Shape, Spread, Timeline,
};
use flare_export::svg::frame_svg;
use glamx::{DAffine2, DVec2};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

/// A document with one shape, and the library's pictures, rendered to an SVG.
fn svg_of(shape: Shape, pictures: Vec<Bitmap>) -> String {
    let scene_id = SceneId::new();
    let layer = Layer::new(
        LayerId::new(),
        "L",
        vec![FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape))],
    )
    .expect("layer");
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(scene_id, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document")
    .with_bitmaps(pictures)
    .expect("bitmaps");
    let frame = flare_eval::evaluate_frame(&document, scene_id, 0).expect("frame");
    frame_svg(&frame, 40, 40, Rgba8::TRANSPARENT)
        .expect("svg")
        .text
}

#[test]
fn a_radial_gradient_with_three_stops_and_a_reflect_spread_is_written() {
    let gradient = Gradient::new(
        GradientKind::Radial,
        point(10.0, 10.0),
        point(14.0, 10.0),
        Spread::Reflect,
        &[
            GradientStop::new(0.0, Rgba8::opaque(255, 0, 0)).expect("stop"),
            GradientStop::new(0.5, Rgba8::opaque(0, 255, 0)).expect("stop"),
            GradientStop::new(1.0, Rgba8::opaque(0, 0, 255)).expect("stop"),
        ],
    )
    .expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::WHITE)
        .expect("rect")
        .with_gradient(gradient);
    let text = svg_of(shape, vec![]);
    assert!(text.contains(r#"<radialGradient"#), "{text}");
    assert!(
        text.contains(r#"cx="10" cy="10" r="4" spreadMethod="reflect""#),
        "{text}"
    );
    assert_eq!(text.matches("<stop ").count(), 3, "{text}");
    assert!(text.contains(r##"stop-color="#00ff00""##), "{text}");
}

#[test]
fn a_repeating_linear_gradient_names_its_spread() {
    let gradient = Gradient::new(
        GradientKind::Linear,
        point(0.0, 0.0),
        point(20.0, 0.0),
        Spread::Repeat,
        &[
            GradientStop::new(0.0, Rgba8::opaque(255, 0, 0)).expect("stop"),
            GradientStop::new(1.0, Rgba8::opaque(0, 0, 255)).expect("stop"),
        ],
    )
    .expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::WHITE)
        .expect("rect")
        .with_gradient(gradient);
    let text = svg_of(shape, vec![]);
    assert!(
        text.contains(r#"<linearGradient"#) && text.contains(r#"spreadMethod="repeat""#),
        "{text}"
    );
}

fn picture() -> Bitmap {
    let pixels = [
        255u8, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255,
    ]
    .to_vec();
    Bitmap::new(BitmapId::new(), "tile", 2, 2, pixels).expect("bitmap")
}

#[test]
fn a_tiled_bitmap_fill_is_a_pattern_with_the_picture_in_it() {
    let picture = picture();
    let fill = BitmapFill::new(
        picture.id(),
        Transform2D::new(DAffine2::from_scale(DVec2::splat(4.0))).expect("finite"),
        true,
        false,
    )
    .expect("fill");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::WHITE)
        .expect("rect")
        .with_bitmap_fill(fill);
    let text = svg_of(shape, vec![picture]);
    assert!(text.contains(r#"<pattern id="pat0" patternUnits="userSpaceOnUse" width="2" height="2" patternTransform="matrix(4 0 0 4 0 0)""#), "{text}");
    assert!(text.contains(r#"fill="url(#pat0)""#), "{text}");
    assert!(text.contains(r#"image-rendering="pixelated""#), "{text}");
    assert!(
        text.contains("data:image/png;base64,"),
        "the picture is embedded"
    );
}

#[test]
fn an_untiled_bitmap_fill_shows_one_picture_clipped_to_the_shape() {
    let picture = picture();
    let fill = BitmapFill::new(picture.id(), Transform2D::IDENTITY, false, true).expect("fill");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::WHITE)
        .expect("rect")
        .with_bitmap_fill(fill);
    let text = svg_of(shape, vec![picture]);
    assert!(text.contains(r#"<clipPath id="fillclip0">"#), "{text}");
    assert!(
        text.contains(r#"<g clip-path="url(#fillclip0)"><image width="2" height="2""#),
        "{text}"
    );
    assert!(!text.contains("<pattern"), "one picture is not a pattern");
    assert!(
        !text.contains("image-rendering"),
        "a smooth picture is not pixelated"
    );
}
