//! SWF publishing writes radial and multi-stop gradients, their spread, and a shape with a bitmap
//! fill as its flat colour (with a note), so a player gets the same paint the renderer makes.
use super::*;
use flare_core::DocumentPoint;
use flare_document::{Gradient, GradientKind, GradientStop, Spread};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn stop(offset: f64, color: Rgba8) -> GradientStop {
    GradientStop::new(offset, color).expect("stop")
}

/// The fill styles of every DefineShape in the published movie.
fn fill_styles_of(bytes: &[u8]) -> Vec<swf::FillStyle> {
    let parsed = parse(bytes);
    parsed
        .tags
        .iter()
        .filter_map(|tag| match tag {
            Tag::DefineShape(shape) => Some(shape.styles.fill_styles.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn one_shape_scene(shape: Shape) -> Document {
    let scene = one_frame_scene("S", vec![shape], 1);
    document(40, 40, vec![scene], vec![])
}

#[test]
fn a_radial_gradient_with_three_stops_and_reflect_is_a_swf_radial_gradient() {
    let gradient = Gradient::new(
        GradientKind::Radial,
        point(10.0, 10.0),
        point(14.0, 10.0),
        Spread::Reflect,
        &[
            stop(0.0, Rgba8::opaque(255, 0, 0)),
            stop(0.5, Rgba8::opaque(0, 255, 0)),
            stop(1.0, Rgba8::opaque(0, 0, 255)),
        ],
    )
    .expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::WHITE)
        .expect("rect")
        .with_gradient(gradient);
    let bytes = publish_swf(&one_shape_scene(shape), &PublishOptions::default())
        .expect("publish")
        .bytes;
    let styles = fill_styles_of(&bytes);
    let radial = styles
        .iter()
        .find_map(|style| match style {
            swf::FillStyle::RadialGradient(g) => Some(g.clone()),
            _ => None,
        })
        .expect("a radial gradient fill");
    assert_eq!(radial.spread, swf::GradientSpread::Reflect);
    assert_eq!(radial.records.len(), 3);
    assert_eq!(radial.records[1].ratio, 128);
    assert_eq!(radial.records[1].color.g, 255);
}

#[test]
fn a_shape_with_a_bitmap_fill_is_flat_and_the_publish_says_so() {
    let picture = flare_document::Bitmap::new(
        flare_core::BitmapId::new(),
        "tile",
        1,
        1,
        vec![0, 0, 0, 255],
    )
    .expect("bitmap");
    let fill = flare_document::BitmapFill::new(
        picture.id(),
        flare_core::Transform2D::IDENTITY,
        true,
        true,
    )
    .expect("fill");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 30.0, 30.0, Rgba8::opaque(9, 9, 9))
        .expect("rect")
        .with_bitmap_fill(fill);
    let scene = one_frame_scene("S", vec![shape], 1);
    let document = document(40, 40, vec![scene], vec![])
        .with_bitmaps(vec![picture])
        .expect("bitmaps");
    let published = publish_swf(&document, &PublishOptions::default()).expect("publish");
    let styles = fill_styles_of(&published.bytes);
    assert!(
        styles
            .iter()
            .any(|style| matches!(style, swf::FillStyle::Color(c) if c.r == 9)),
        "the flat colour is the fill"
    );
    assert!(
        published
            .diagnostics
            .iter()
            .any(|d| d.message.contains("bitmap fills")),
        "{:?}",
        published.diagnostics
    );
}
