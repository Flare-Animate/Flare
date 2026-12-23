//! Deformers in a frame: on an instance and on a keyframe, and tweened.

use super::*;
use flare_core::{Rgba8, ShapeId};
use flare_document::{Deformer, Grid, PathSegment};

/// A 100 by 50 rectangle at the origin.
fn art() -> Shape {
    Shape::rect(
        ShapeId::new(),
        0.0,
        0.0,
        100.0,
        50.0,
        Rgba8::opaque(200, 0, 0),
    )
    .expect("rect")
}

fn grid() -> Deformer {
    Deformer::Grid(Grid::new(DVec2::ZERO, DVec2::new(100.0, 50.0), 3, 3).expect("grid"))
}

/// The grid's top middle point pulled up 20: the top edge bulges.
fn bulge() -> Deformer {
    grid().moved(1, DVec2::new(50.0, -20.0)).expect("moved")
}

fn highest(shape: &Shape) -> f64 {
    shape
        .path()
        .iter()
        .filter_map(|s| match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                Some(p.as_vec().y)
            }
            PathSegment::Close => None,
        })
        .fold(f64::INFINITY, f64::min)
}

fn symbol_of_art() -> (SymbolId, Symbol) {
    let id = SymbolId::new();
    let tl = timeline(vec![vec![FrameSpan::new(
        0,
        NonZeroU32::new(1).expect("nonzero"),
        Content::Shape(art()),
    )]]);
    (id, Symbol::new(id, "Art", tl))
}

fn deformed(
    start: u32,
    duration: u32,
    symbol: SymbolId,
    x: f64,
    deformer: Option<Deformer>,
) -> FrameSpan {
    let instance = Instance::new(InstanceId::new(), symbol, at(x)).with_deformer(deformer);
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Instance(instance),
    )
}

#[test]
fn an_instances_deformer_bends_its_symbols_artwork_where_the_instance_is() {
    let (id, symbol) = symbol_of_art();
    let scene = timeline(vec![vec![deformed(0, 10, id, 200.0, Some(bulge()))]]);
    let (doc, scene_id) = document(scene, vec![symbol]);
    let frame = evaluate_frame(&doc, scene_id, 0).expect("eval");
    let drawn = &frame.shapes[0];
    assert_eq!(
        drawn.transform.translation.x, 200.0,
        "in the instance's place"
    );
    assert!(matches!(drawn.shape, Cow::Owned(_)));
    let top = highest(&drawn.shape);
    assert!((top + 20.0).abs() < 0.5, "bulged to -20: {top}");
    assert!(frame.warnings.is_empty(), "{:?}", frame.warnings);
}

#[test]
fn a_deformer_at_rest_costs_nothing_the_shape_is_the_documents_own() {
    let (id, symbol) = symbol_of_art();
    let scene = timeline(vec![vec![deformed(0, 10, id, 0.0, Some(grid()))]]);
    let (doc, scene_id) = document(scene, vec![symbol]);
    let frame = evaluate_frame(&doc, scene_id, 0).expect("eval");
    assert!(matches!(frame.shapes[0].shape, Cow::Borrowed(_)));
    assert_eq!(frame.shapes[0].phase, 0);
}

#[test]
fn a_motion_tween_bends_the_artwork_part_of_the_way_and_each_step_is_its_own_picture() {
    let (id, symbol) = symbol_of_art();
    // From no deformer (straight) to the bulge, over 10 frames.
    let scene = timeline(vec![vec![
        deformed(0, 10, id, 0.0, None).with_tween(Tween::Linear),
        deformed(10, 1, id, 0.0, Some(bulge())),
    ]]);
    let (doc, scene_id) = document(scene, vec![symbol]);
    let top_at = |f| highest(&evaluate_frame(&doc, scene_id, f).expect("eval").shapes[0].shape);
    assert!((top_at(0) - 0.0).abs() < 1e-6, "straight at the start");
    assert!(
        (top_at(5) + 10.0).abs() < 0.5,
        "half way at frame 5: {}",
        top_at(5)
    );
    assert!((top_at(10) + 20.0).abs() < 0.5, "all the way at the end");
    let signature = |f| evaluate_frame(&doc, scene_id, f).expect("eval").signature();
    assert_ne!(signature(4), signature(5));
    assert_eq!(signature(5), signature(5));
}

#[test]
fn a_keyframes_deformer_bends_everything_it_holds_together_in_the_layers_space() {
    let (id, symbol) = symbol_of_art();
    // A shape and an instance on one keyframe: a character of several parts.
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(10).expect("nonzero"),
        Content::Shape(art()),
    )
    .with_extras(vec![Content::Instance(Instance::new(
        InstanceId::new(),
        id,
        at(0.0),
    ))])
    .expect("elements")
    .with_deformer(Some(bulge()));
    let scene = timeline(vec![vec![span]]);
    let (doc, scene_id) = document(scene, vec![symbol]);
    let frame = evaluate_frame(&doc, scene_id, 0).expect("eval");
    assert_eq!(frame.shapes.len(), 2);
    for drawn in &frame.shapes {
        assert!((highest(&drawn.shape) + 20.0).abs() < 0.5, "both bulged");
    }
}

#[test]
fn a_keyframes_deformer_tweens_toward_the_next_keyframes() {
    let span = |start, deformer| {
        FrameSpan::new(
            start,
            NonZeroU32::new(10).expect("nonzero"),
            Content::Shape(art()),
        )
        .with_deformer(deformer)
    };
    let scene = timeline(vec![vec![
        span(0, Some(grid())).with_tween(Tween::Shape),
        span(10, Some(bulge())),
    ]]);
    let (doc, scene_id) = document(scene, vec![]);
    let frame = evaluate_frame(&doc, scene_id, 5).expect("eval");
    let top = highest(&frame.shapes[0].shape);
    assert!((top + 10.0).abs() < 0.5, "half way: {top}");
}

#[test]
fn a_layer_that_follows_another_is_bent_by_that_ones_deformer() {
    use flare_document::LayerLink;
    let (id, symbol) = symbol_of_art();
    let parent_id = LayerId::new();
    let parent = Layer::new(
        parent_id,
        "Parent",
        vec![deformed(0, 10, id, 200.0, Some(bulge()))],
    )
    .expect("parent");
    // The child's drawing lies where the parent's artwork is, 200 along.
    let drawing = Shape::rect(
        ShapeId::new(),
        200.0,
        0.0,
        100.0,
        50.0,
        Rgba8::opaque(0, 0, 200),
    )
    .expect("rect");
    let child = Layer::new(
        LayerId::new(),
        "Child",
        vec![FrameSpan::new(
            0,
            NonZeroU32::new(10).expect("nonzero"),
            Content::Shape(drawing),
        )],
    )
    .expect("child")
    .with_link(Some(LayerLink::new(parent_id, at(200.0))));
    let (doc, scene_id) = document(Timeline::new(vec![child, parent]), vec![symbol]);
    let frame = evaluate_frame(&doc, scene_id, 0).expect("eval");
    let blue = frame
        .shapes
        .iter()
        .find(|s| s.shape.fill() == Rgba8::opaque(0, 0, 200))
        .expect("the child's drawing");
    let top = highest(&blue.shape) + blue.transform.translation.y;
    assert!(
        (top + 20.0).abs() < 0.5,
        "the child bulges with the parent: {top}"
    );
    // Unlinked, it stays flat.
    let mut layers = doc.scenes()[0].timeline().layers().to_vec();
    layers[0] = layers[0].clone().with_link(None);
    let (flat, scene_id) = document(Timeline::new(layers), doc.symbols().to_vec());
    let frame = evaluate_frame(&flat, scene_id, 0).expect("eval");
    let blue = frame
        .shapes
        .iter()
        .find(|s| s.shape.fill() == Rgba8::opaque(0, 0, 200))
        .expect("the child's drawing");
    assert!(highest(&blue.shape).abs() < 0.5);
}
