//! Shape fills beyond a solid colour: radial and multi-stop gradients, their spread, and bitmap
//! fills, checked at pixels where the paint is known.
use super::*;
use flare_core::{BitmapId, DocumentPoint};
use flare_document::{Bitmap, BitmapFill, Gradient, GradientKind, GradientStop, Spread};

const GREEN: Rgba8 = Rgba8::opaque(0, 255, 0);
const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn stop(offset: f64, color: Rgba8) -> GradientStop {
    GradientStop::new(offset, color).expect("stop")
}

fn painted(w: f64, h: f64, gradient: Gradient) -> Shape {
    Shape::rect(ShapeId::new(), 0.0, 0.0, w, h, Rgba8::WHITE)
        .expect("rect")
        .with_gradient(gradient)
}

fn one_shape(shape: Shape) -> (Document, SceneId) {
    scene_with(vec![span(Content::Shape(shape))], vec![])
}

#[test]
fn a_radial_gradient_runs_out_from_its_centre() {
    let gradient = Gradient::new(
        GradientKind::Radial,
        point(20.0, 20.0),
        point(30.0, 20.0),
        Spread::Pad,
        &[stop(0.0, RED), stop(1.0, BLUE)],
    )
    .expect("gradient");
    let (doc, id) = one_shape(painted(40.0, 40.0, gradient));
    let image = draw_sized(&doc, id, Rgba8::WHITE, 40, 40);
    let at = |x, y| image.pixel(x, y).expect("pixel");
    assert!(
        at(20, 20).r > 230 && at(20, 20).b < 25,
        "red at the centre: {:?}",
        at(20, 20)
    );
    // Ten units out is the edge of the radius: blue there, and held beyond it by Pad.
    assert!(
        at(30, 20).b > 230 && at(30, 20).r < 25,
        "blue at the edge: {:?}",
        at(30, 20)
    );
    assert!(
        at(38, 20).b > 230,
        "padded beyond the edge: {:?}",
        at(38, 20)
    );
    let mid = at(25, 20);
    assert!(
        mid.r.abs_diff(127) < 25 && mid.b.abs_diff(127) < 25,
        "halfway: {mid:?}"
    );
    // Along the other axis the same distance is the same colour: it is round, not linear.
    assert!(
        at(20, 30).b > 230 && at(20, 30).r < 25,
        "round: {:?}",
        at(20, 30)
    );
}

#[test]
fn a_three_stop_gradient_passes_through_its_middle_colour() {
    let gradient = Gradient::new(
        GradientKind::Linear,
        point(0.0, 0.0),
        point(100.0, 0.0),
        Spread::Pad,
        &[stop(0.0, RED), stop(0.5, GREEN), stop(1.0, BLUE)],
    )
    .expect("gradient");
    let (doc, id) = one_shape(painted(100.0, 10.0, gradient));
    let image = draw_sized(&doc, id, Rgba8::WHITE, 100, 10);
    let middle = image.pixel(50, 5).expect("pixel");
    assert!(
        middle.g > 230 && middle.r < 40 && middle.b < 40,
        "green at the middle: {middle:?}"
    );
}

#[test]
fn a_repeating_gradient_starts_again_beyond_its_end() {
    let gradient = Gradient::new(
        GradientKind::Linear,
        point(0.0, 0.0),
        point(50.0, 0.0),
        Spread::Repeat,
        &[stop(0.0, RED), stop(1.0, BLUE)],
    )
    .expect("gradient");
    let (doc, id) = one_shape(painted(100.0, 10.0, gradient));
    let image = draw_sized(&doc, id, Rgba8::WHITE, 100, 10);
    let (before, after) = (
        image.pixel(10, 5).expect("pixel"),
        image.pixel(60, 5).expect("pixel"),
    );
    assert!(
        before.r.abs_diff(after.r) < 12 && before.b.abs_diff(after.b) < 12,
        "repeat: {before:?} vs {after:?}"
    );
}

fn two_by_two(bitmap_colors: [Rgba8; 4]) -> Bitmap {
    let pixels: Vec<u8> = bitmap_colors
        .iter()
        .flat_map(|c| [c.r, c.g, c.b, c.a])
        .collect();
    Bitmap::new(BitmapId::new(), "picture", 2, 2, pixels).expect("bitmap")
}

fn bitmap_shape(w: f64, h: f64, fill: BitmapFill) -> Shape {
    Shape::rect(ShapeId::new(), 0.0, 0.0, w, h, Rgba8::WHITE)
        .expect("rect")
        .with_bitmap_fill(fill)
}

#[test]
fn a_tiled_bitmap_fill_repeats_its_picture_across_the_shape() {
    // Top-left pixel green, the rest blue: a green dot in each tile of the 2-pixel picture.
    let picture = two_by_two([GREEN, BLUE, BLUE, BLUE]);
    let fill = BitmapFill::new(picture.id(), Transform2D::IDENTITY, true, false).expect("fill");
    let doc = scene_with(
        vec![span(Content::Shape(bitmap_shape(8.0, 8.0, fill)))],
        vec![],
    );
    let (doc, id) = doc;
    let doc = doc.with_bitmaps(vec![picture]).expect("bitmaps");
    let image = draw_sized(&doc, id, Rgba8::WHITE, 8, 8);
    let green = |x, y| image.pixel(x, y).expect("pixel").g > 200;
    assert!(
        green(0, 0) && green(2, 0) && green(4, 0) && green(6, 0),
        "dots every 2 pixels"
    );
    assert!(
        !green(1, 0) && !green(3, 1),
        "the rest of each tile is blue"
    );
    assert!(green(0, 6) && green(4, 6), "and on every row of tiles");
}

#[test]
fn a_bitmap_fill_that_is_not_tiled_shows_only_its_own_rectangle() {
    let picture = two_by_two([GREEN, GREEN, GREEN, GREEN]);
    let fill = BitmapFill::new(picture.id(), Transform2D::IDENTITY, false, false).expect("fill");
    let (doc, id) = scene_with(
        vec![span(Content::Shape(bitmap_shape(8.0, 8.0, fill)))],
        vec![],
    );
    let doc = doc.with_bitmaps(vec![picture]).expect("bitmaps");
    let image = draw_sized(&doc, id, Rgba8::WHITE, 8, 8);
    assert!(
        image.pixel(1, 1).expect("pixel").g > 200,
        "inside the 2x2 picture"
    );
    assert_eq!(
        image.pixel(5, 5),
        Some(Rgba8::WHITE),
        "beyond it, the background shows"
    );
}

#[test]
fn a_bitmap_fill_follows_its_transform() {
    use glamx::{DAffine2, DVec2};
    // Each picture pixel covers 4 units, so the 2x2 picture spans 8 units and tiles every 8.
    let picture = two_by_two([GREEN, BLUE, BLUE, BLUE]);
    let scale = DAffine2::from_scale(DVec2::splat(4.0));
    let fill = BitmapFill::new(
        picture.id(),
        Transform2D::new(scale).expect("finite"),
        true,
        false,
    )
    .expect("fill");
    let (doc, id) = scene_with(
        vec![span(Content::Shape(bitmap_shape(16.0, 4.0, fill)))],
        vec![],
    );
    let doc = doc.with_bitmaps(vec![picture]).expect("bitmaps");
    let image = draw_sized(&doc, id, Rgba8::WHITE, 16, 4);
    let green = |x, y| image.pixel(x, y).expect("pixel").g > 200;
    assert!(
        green(1, 1) && green(9, 1),
        "the green pixel is 4 units square, repeated at 8"
    );
    assert!(!green(5, 1), "blue in the rest of the tile");
}
