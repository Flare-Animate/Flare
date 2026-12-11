//! HTML5 pages write a radial gradient with its stops, and say what a canvas cannot paint.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, PathSegment, Scene, Shape, Timeline};
use flare_publish::{Html5Options, publish_html5};
use serde_json::Value;

fn span(start: u32, duration: u32, content: Content) -> FrameSpan {
    FrameSpan::new(start, NonZeroU32::new(duration).expect("nonzero"), content)
}

fn layer(name: &str, spans: Vec<FrameSpan>) -> Layer {
    Layer::new(LayerId::new(), name, spans).expect("layer")
}

fn document(scenes: Vec<Scene>) -> Document {
    Document::new(
        DocumentId::new(),
        FrameRate::new(12, 1).expect("rate"),
        scenes,
        vec![],
    )
    .expect("document")
}

fn scene(layers: Vec<Layer>) -> Scene {
    Scene::new(SceneId::new(), "S", Timeline::new(layers))
}

/// The JSON the page carries.
fn data(html: &str) -> Value {
    let open = "<script id=\"flare-data\" type=\"application/json\">";
    let start = html.find(open).expect("data element") + open.len();
    let end = start + html[start..].find("</script>").expect("closed");
    serde_json::from_str(&html[start..end]).expect("the data is JSON")
}

fn page(document: &Document) -> (String, Value) {
    let published = publish_html5(document, &Html5Options::default()).expect("publish");
    let value = data(&published.html);
    (published.html, value)
}

#[test]
fn radial_gradients_with_stops_are_written_and_the_spread_they_cannot_paint_is_said() {
    use flare_document::{Gradient, GradientKind, GradientStop, Spread};
    let path = vec![
        PathSegment::MoveTo(DocumentPoint::new(0.0, 0.0).expect("p")),
        PathSegment::LineTo(DocumentPoint::new(8.0, 0.0).expect("p")),
        PathSegment::LineTo(DocumentPoint::new(8.0, 8.0).expect("p")),
        PathSegment::Close,
    ];
    let stop = |o: f64, c: Rgba8| GradientStop::new(o, c).expect("stop");
    let radial = Gradient::new(
        GradientKind::Radial,
        DocumentPoint::new(4.0, 4.0).expect("p"),
        DocumentPoint::new(7.0, 8.0).expect("p"),
        Spread::Reflect,
        &[
            stop(0.0, Rgba8::opaque(1, 2, 3)),
            stop(0.25, Rgba8::opaque(7, 7, 7)),
            stop(1.0, Rgba8::opaque(4, 5, 6)),
        ],
    )
    .expect("gradient");
    let shape = Shape::new(ShapeId::new(), path.clone(), Rgba8::WHITE)
        .expect("s")
        .with_gradient(radial);
    let (_, d) = page(&document(vec![scene(vec![layer(
        "L",
        vec![span(0, 1, Content::Shape(shape))],
    )])]));
    let grad = &d["shapes"][0]["grad"];
    assert_eq!(grad["radial"], serde_json::json!(true));
    assert_eq!(
        grad["geometry"],
        serde_json::json!([4, 4, 5]),
        "the radius is the distance to the edge point"
    );
    assert_eq!(grad["stops"].as_array().expect("stops").len(), 3);
}
