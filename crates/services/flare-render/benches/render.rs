//! Evaluate-and-render cost for a 1280x720 stage.
//!
//! The documents are deterministic and built outside the timed section. `evaluate` is timed
//! apart from `render` so a regression can be pinned on one of them. Output allocation and
//! destruction are inside the timed region, as in a real frame.
#![allow(clippy::expect_used, missing_docs)]

use std::hint::black_box;
use std::num::NonZeroU32;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use flare_core::{DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Stage, Timeline};
use flare_render::render;

fn document(count: usize, gradient: bool) -> (Document, SceneId) {
    let scene_id = SceneId::new();
    let layers = (0..count)
        .map(|i| {
            let x = (i % 80) as f64 * 16.0;
            let y = (i / 80) as f64 * 16.0 % 700.0;
            let fill = Rgba8::new(40 + (i % 200) as u8, 90, 160, 255);
            let mut shape =
                Shape::ellipse(ShapeId::new(), x + 8.0, y + 8.0, 7.0, 7.0, fill).expect("ellipse");
            if gradient {
                let p = |x, y| flare_core::DocumentPoint::new(x, y).expect("finite");
                let g = flare_document::Gradient::linear(
                    p(x, y),
                    p(x + 16.0, y + 16.0),
                    fill,
                    Rgba8::opaque(250, 250, 250),
                )
                .expect("gradient");
                shape = shape.with_gradient(g);
            }
            let span = FrameSpan::new(
                0,
                NonZeroU32::new(24).expect("nonzero"),
                Content::Shape(shape),
            );
            Layer::new(LayerId::new(), format!("L{i}"), vec![span]).expect("layer")
        })
        .collect();
    let scene = Scene::new(scene_id, "S", Timeline::new(layers));
    let rate = FrameRate::new(24, 1).expect("rate");
    let stage = Stage::new(1280, 720, Rgba8::WHITE).expect("stage");
    let doc = Document::new(DocumentId::new(), rate, vec![scene], vec![])
        .expect("document")
        .with_stage(stage);
    (doc, scene_id)
}

fn evaluate(c: &mut Criterion) {
    let mut group = c.benchmark_group("evaluate_frame");
    for count in [100, 1_000, 5_000] {
        let (doc, scene) = document(count, false);
        group.bench_with_input(BenchmarkId::from_parameter(count), &count, |b, _| {
            b.iter(|| black_box(flare_eval::evaluate_frame(&doc, scene, 3).expect("frame")));
        });
    }
    group.finish();
}

fn render_full(c: &mut Criterion) {
    let mut group = c.benchmark_group("render_1280x720");
    group.sample_size(20);
    for (count, gradient) in [
        (100, false),
        (1_000, false),
        (5_000, false),
        (20_000, false),
    ] {
        let (doc, scene) = document(count, gradient);
        let frame = flare_eval::evaluate_frame(&doc, scene, 3).expect("frame");
        let label = format!("{count}{}", if gradient { "_gradient" } else { "" });
        group.bench_function(BenchmarkId::from_parameter(label), |b| {
            b.iter(|| black_box(render(&frame, 1280, 720, Rgba8::WHITE).expect("render")));
        });
    }
    group.finish();
}

/// Onion skinning draws every ghost in full before the frame itself, so its cost grows with the
/// range; this is what bounds `MAX_ONION_FRAMES` in the editor.
fn render_onion_range(c: &mut Criterion) {
    let mut group = c.benchmark_group("onion_1280x720_100_shapes");
    group.sample_size(10);
    let (doc, scene) = document(100, false);
    let frame = flare_eval::evaluate_frame(&doc, scene, 3).expect("frame");
    for ghosts in [0_usize, 8, 16, 24] {
        let tint = Some(Rgba8::opaque(40, 110, 255));
        let list: Vec<_> = (0..ghosts).map(|_| (&frame, 0.3_f32, tint)).collect();
        group.bench_function(BenchmarkId::from_parameter(ghosts), |b| {
            b.iter(|| {
                black_box(
                    flare_render::render_onion(&list, &frame, 1280, 720, Rgba8::WHITE)
                        .expect("render"),
                )
            });
        });
    }
    group.finish();
}

/// A document of `count` static shapes over `frames` frames, plus one shape that is drawn on
/// frame `f` only, at a place of its own: so every frame draws something the others do not, as
/// an animation does, and stepping through them changes which ghost is new.
fn stepping_document(count: usize, frames: u32) -> (Document, SceneId) {
    let scene_id = SceneId::new();
    let rate = FrameRate::new(24, 1).expect("rate");
    let mut layers: Vec<Layer> = (0..count)
        .map(|i| {
            let x = (i % 80) as f64 * 16.0;
            let y = (i / 80) as f64 * 16.0 % 700.0;
            let fill = Rgba8::new(40 + (i % 200) as u8, 90, 160, 255);
            let shape =
                Shape::ellipse(ShapeId::new(), x + 8.0, y + 8.0, 7.0, 7.0, fill).expect("ellipse");
            let span = FrameSpan::new(
                0,
                NonZeroU32::new(frames).expect("nonzero"),
                Content::Shape(shape),
            );
            Layer::new(LayerId::new(), format!("L{i}"), vec![span]).expect("layer")
        })
        .collect();
    for f in 0..frames {
        let shape = Shape::ellipse(
            ShapeId::new(),
            60.0 + f64::from(f) * 24.0,
            650.0,
            9.0,
            9.0,
            Rgba8::opaque(250, 60, 40),
        )
        .expect("ellipse");
        let span = FrameSpan::new(f, NonZeroU32::MIN, Content::Shape(shape));
        layers.push(Layer::new(LayerId::new(), format!("M{f}"), vec![span]).expect("layer"));
    }
    let scene = Scene::new(scene_id, "S", Timeline::new(layers));
    let stage = Stage::new(1280, 720, Rgba8::WHITE).expect("stage");
    let doc = Document::new(DocumentId::new(), rate, vec![scene], vec![])
        .expect("document")
        .with_stage(stage);
    (doc, scene_id)
}

/// Stepping through the frames with onion skin on: each step shows the next frame, so the ghosts
/// move by one frame and only one of them is new. The frames are evaluated outside the timed
/// section, as a playhead's are.
fn stepping_frames(doc: &Document, scene: SceneId, frames: u32) -> Vec<flare_eval::Frame<'_>> {
    (0..frames)
        .map(|f| flare_eval::evaluate_frame(doc, scene, f).expect("frame"))
        .collect()
}

/// One ghost of a step: the frame, its opacity and its tint.
type Ghost<'a, 'f> = (&'a flare_eval::Frame<'f>, f32, Option<Rgba8>);

/// The ghosts and the frame shown at step `step`: the `ghosts` frames after the shown one, of a
/// cycle of the frames, at full strength, with the shown frame on top.
fn stepping_window<'a, 'f>(
    frames: &'a [flare_eval::Frame<'f>],
    step: usize,
    ghosts: usize,
) -> (Vec<Ghost<'a, 'f>>, &'a flare_eval::Frame<'f>) {
    let n = frames.len();
    let shown = &frames[step % n];
    let list = (1..=ghosts)
        .map(|k| {
            (
                &frames[(step + k) % n],
                0.3_f32,
                Some(Rgba8::opaque(40, 110, 255)),
            )
        })
        .collect();
    (list, shown)
}

/// The uncached cost of stepping: every ghost is drawn again on each step, as before the picture
/// cache. Measured as the baseline for `onion_step_cached`.
fn onion_step_uncached(c: &mut Criterion) {
    let mut group = c.benchmark_group("onion_step_1280x720_uncached");
    group.sample_size(10);
    let frames_count = 40_u32;
    let (doc, scene) = stepping_document(100, frames_count);
    let frames = stepping_frames(&doc, scene, frames_count);
    for ghosts in [8_usize, 24] {
        let mut step = 0_usize;
        group.bench_function(BenchmarkId::from_parameter(ghosts), |b| {
            b.iter(|| {
                let (list, shown) = stepping_window(&frames, step, ghosts);
                step += 1;
                black_box(
                    flare_render::render_onion(&list, shown, 1280, 720, Rgba8::WHITE)
                        .expect("render"),
                )
            });
        });
    }
    group.finish();
}

/// Stepping through the frames with the ghosts kept between frames, as the render worker does:
/// each step draws the frame and the one ghost that came into the range, and takes the others.
fn onion_step_cached(c: &mut Criterion) {
    let mut group = c.benchmark_group("onion_step_1280x720_cached");
    group.sample_size(10);
    let frames_count = 40_u32;
    let (doc, scene) = stepping_document(100, frames_count);
    let doc = std::sync::Arc::new(doc);
    let frames = stepping_frames(&doc, scene, frames_count);
    for ghosts in [8_usize, 24] {
        let mut cache = flare_render::OnionCache::default();
        let mut step = 0_usize;
        group.bench_function(BenchmarkId::from_parameter(ghosts), |b| {
            b.iter(|| {
                let (list, shown) = stepping_window(&frames, step, ghosts);
                step += 1;
                black_box(
                    flare_render::render_onion_viewport_cached(
                        &mut cache,
                        &doc,
                        &list,
                        shown,
                        &flare_render::Viewport::full(1280, 720),
                        [1280, 720],
                        Rgba8::WHITE,
                    )
                    .expect("render"),
                )
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    evaluate,
    render_full,
    render_onion_range,
    onion_step_uncached,
    onion_step_cached
);
criterion_main!(benches);
