use super::*;
use flare_core::{InstanceId, Rgba8, ShapeId, SymbolId, Transform2D};
use flare_document::{Bend, BendVertex, Deformer, Grid, Instance, Shape, Symbol, VertexKind};
use glamx::DVec2;

fn document_with(spans: Vec<FrameSpan>, symbols: Vec<Symbol>) -> Document {
    let layer = Layer::new(LayerId::new(), "L", spans).expect("layer");
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]))],
        symbols,
    )
    .expect("document")
}

#[test]
fn deformers_on_instances_and_keyframes_are_kept_point_for_point() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("deformers.flare");
    let grid = Deformer::Grid(
        Grid::new(DVec2::new(-10.0, -5.0), DVec2::new(40.0, 20.0), 4, 3).expect("grid"),
    )
    .moved(5, DVec2::new(3.25, -9.5))
    .expect("moved");
    // One grid point with handles of its own.
    let grid = match grid {
        Deformer::Grid(g) => {
            let mut handles = g.handles();
            handles[6] = Some(flare_document::GridHandles {
                left: DVec2::new(-2.0, 1.0),
                right: DVec2::new(4.5, -3.0),
                up: DVec2::new(0.5, -2.0),
                down: DVec2::new(0.0, 3.0),
            });
            Deformer::Grid(g.with_handles(handles).expect("handles"))
        }
        other => other,
    };
    // A bend line with a cusp, its handles each their own way, and a corner.
    let mut vertices = vec![BendVertex::default(); 4];
    vertices[1] = BendVertex::new(
        VertexKind::Cusp,
        DVec2::new(-4.0, 9.5),
        DVec2::new(6.0, 2.0),
    );
    vertices[2] = BendVertex::new(VertexKind::Corner, DVec2::ZERO, DVec2::ZERO);
    let bend = Deformer::Bend(
        Bend::straight(DVec2::ZERO, DVec2::new(100.0, 0.0), 4)
            .and_then(|b| b.with_vertices(vertices))
            .expect("bend"),
    )
    .moved(3, DVec2::new(60.0, 40.0))
    .expect("moved");
    let art =
        || Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, Rgba8::opaque(1, 2, 3)).expect("rect");
    let symbol = SymbolId::new();
    let symbols = vec![Symbol::new(
        symbol,
        "Arm",
        Timeline::new(vec![
            Layer::new(
                LayerId::new(),
                "A",
                vec![FrameSpan::new(
                    0,
                    NonZeroU32::new(1).expect("one"),
                    Content::Shape(art()),
                )],
            )
            .expect("layer"),
        ]),
    )];
    let instance = Instance::new(InstanceId::new(), symbol, Transform2D::IDENTITY)
        .with_deformer(Some(bend.clone()));
    let spans = vec![
        FrameSpan::new(
            0,
            NonZeroU32::new(3).expect("three"),
            Content::Instance(instance),
        ),
        FrameSpan::new(3, NonZeroU32::new(3).expect("three"), Content::Shape(art()))
            .with_deformer(Some(grid.clone())),
        FrameSpan::new(6, NonZeroU32::new(3).expect("three"), Content::Empty),
    ];
    let document = document_with(spans, symbols);
    save(&document, &path).expect("save");
    let loaded = load(&path).expect("load");
    assert_eq!(loaded, document);
    let spans = loaded.scenes()[0].timeline().layers()[0].spans();
    let Content::Instance(instance) = spans[0].content() else {
        panic!("an instance");
    };
    assert_eq!(instance.deformer(), Some(&bend));
    assert_eq!(spans[1].deformer(), Some(&grid));
    assert_eq!(spans[2].deformer(), None, "none stays none");
}
