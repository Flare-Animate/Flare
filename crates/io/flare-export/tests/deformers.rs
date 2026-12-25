//! XFL cannot hold Flare's deformers: an export says so for a layer that has one and writes the
//! artwork without it; a layer without one is not mentioned.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Deformer, Document, FrameSpan, Grid, Layer, Scene, Shape, Timeline};
use glamx::DVec2;

fn notes(layers: Vec<Layer>) -> Vec<String> {
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(layers));
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![],
    )
    .expect("document");
    flare_export::export_xfl(&document)
        .expect("export")
        .diagnostics
        .into_iter()
        .map(|d| d.message)
        .collect()
}

fn layer(name: &str, deformer: Option<Deformer>) -> Layer {
    let shape =
        Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, Rgba8::opaque(1, 2, 3)).expect("rect");
    let span = FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)).with_deformer(deformer);
    Layer::new(LayerId::new(), name, vec![span]).expect("layer")
}

#[test]
fn a_layer_with_a_deformer_is_reported_and_a_plain_one_is_not() {
    let grid = Deformer::Grid(Grid::new(DVec2::ZERO, DVec2::splat(10.0), 2, 2).expect("grid"));
    let bent = notes(vec![layer("Bent", Some(grid))]);
    assert_eq!(
        bent.iter().filter(|m| m.contains("deformers")).count(),
        1,
        "{bent:?}"
    );
    let plain = notes(vec![layer("Plain", None)]);
    assert!(!plain.iter().any(|m| m.contains("deformers")), "{plain:?}");
}
