//! What the Selection tool's pointer mark costs: `reshape::grab_at`, asked each time the pointer
//! moves over the stage, against how many merged lines the keyframe holds (10 000 is the most a
//! keyframe may hold). Each line is a pencil line of 24 points, in rows. The pointer is either
//! away from the drawing or among the lines, on one of them. The drawing is made outside the
//! timed section.
#![allow(clippy::expect_used, missing_docs)]

use std::hint::black_box;
use std::num::NonZeroU32;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use flare_core::{DocumentId, DocumentPoint, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{
    Content, Document, FrameSpan, Layer, PathSegment, Scene, Shape, Stroke, Timeline,
};
use flare_tools::reshape::grab_at;
use glamx::DVec2;

const POINTS: usize = 24;

fn wavy_line(i: usize) -> Shape {
    let y = (i % 100) as f64 * 10.0;
    let x0 = (i / 100) as f64 * 20.0;
    let path = (0..POINTS)
        .map(|k| {
            let p =
                DocumentPoint::new(x0 + k as f64 * 0.8, y + (k as f64 * 0.7).sin()).expect("point");
            if k == 0 {
                PathSegment::MoveTo(p)
            } else {
                PathSegment::LineTo(p)
            }
        })
        .collect();
    Shape::new(ShapeId::new(), path, Rgba8::TRANSPARENT)
        .expect("shape")
        .with_stroke(Stroke::new(2.0, Rgba8::opaque(0, 0, 0)).expect("stroke"))
        .merged(true)
}

fn drawing(lines: usize) -> (Document, SceneId) {
    let span = FrameSpan::new(0, NonZeroU32::MIN, Content::Empty)
        .with_elements((0..lines).map(|i| Content::Shape(wavy_line(i))).collect())
        .expect("valid")
        .expect("not empty");
    let layer = Layer::new(LayerId::new(), "L", vec![span]).expect("layer");
    let scene = SceneId::new();
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(
        DocumentId::new(),
        rate,
        vec![Scene::new(scene, "S", Timeline::new(vec![layer]))],
        vec![],
    )
    .expect("document");
    (document, scene)
}

fn mark(c: &mut Criterion) {
    let mut group = c.benchmark_group("reshape_grab_at");
    for lines in [100, 1_000, 10_000] {
        let (document, scene) = drawing(lines);
        let away = DVec2::new(-500.0, -500.0);
        group.bench_with_input(BenchmarkId::new("away", lines), &document, |b, d| {
            b.iter(|| black_box(grab_at(d, scene, 0, None, away, 6.0)));
        });
        // On the middle of a line in the middle row.
        let among = DVec2::new(8.0, 500.0);
        group.bench_with_input(BenchmarkId::new("among", lines), &document, |b, d| {
            b.iter(|| black_box(grab_at(d, scene, 0, None, among, 6.0)));
        });
    }
    group.finish();
}

/// The same drawings as the pointer benchmark, crossed by a line down the first column.
fn intersections(c: &mut Criterion) {
    use flare_tools::drawing::{Target, draw_shapes};
    for count in [100, 1_000] {
        let (doc, scene) = drawing(count);
        let line = Shape::line(
            ShapeId::new(),
            (8., -5.),
            (8., 1005.),
            Stroke::new(2., Rgba8::WHITE).expect("stroke"),
        )
        .expect("line")
        .merged(true);
        let plan = || {
            draw_shapes(
                &doc,
                scene,
                Target::Default,
                0,
                None,
                vec![line.clone()],
                "Ink",
            )
            .expect("merged")
        };
        assert_eq!(plan().placed.len(), 101);
        c.bench_function(&format!("merge/cross/{count}"), |b| {
            b.iter(|| black_box(plan()))
        });
    }
}

fn taper(c: &mut Criterion) {
    use flare_tools::brush::{BrushStroke, InputSample, Taper};
    let brush = BrushStroke {
        taper: Taper::new(20., 20.),
        ..BrushStroke::new(8., flare_input::PressureCurve::new(0., 1.))
    };
    for count in [2, 2000] {
        let samples: Vec<_> = (0..count)
            .map(|i| {
                let x = i as f64 * 600. / (count - 1) as f64;
                InputSample::mouse(x, (x * 0.04).sin() * 30.).expect("point")
            })
            .collect();
        c.bench_function(&format!("merge/taper/{count}"), |b| {
            b.iter(|| black_box(brush.sides(&samples, 2.).expect("stroke")))
        });
    }
}

criterion_group!(benches, mark, intersections, taper);
criterion_main!(benches);
