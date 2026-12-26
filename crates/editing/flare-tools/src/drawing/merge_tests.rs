//! Drawing merged shapes into a layer: the same places and refusals as any drawing, with the
//! keyframe's merged drawing cut and joined in the one undo step.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, FrameSpan, Shape, Tween};

use super::*;
use crate::test_support::*;

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn merged(x: f64, fill: Rgba8) -> Shape {
    Shape::rect(ShapeId::new(), x, 0.0, 20.0, 20.0, fill)
        .expect("rect")
        .merged(true)
}

fn draw(f: &mut Fixture, frame: u32, shapes: Vec<Shape>) -> Result<DrawPlan, DrawRefusal> {
    let plan = draw_shapes(
        f.session.document(),
        f.scene,
        Target::Layer(f.layer),
        frame,
        None,
        shapes,
        "Layer 1",
    )?;
    f.session.apply(plan.commands.clone()).expect("apply");
    Ok(plan)
}

fn span_at(f: &Fixture, frame: u32) -> FrameSpan {
    f.session.document().scenes()[0].timeline().layers()[0]
        .span_at(frame)
        .expect("a keyframe")
        .clone()
}

#[test]
fn a_merged_fill_of_the_same_colour_joins_the_one_there_in_one_undo_step() {
    let mut f = fixture();
    draw(&mut f, 0, vec![merged(0.0, RED)]).expect("first");
    let plan = draw(&mut f, 0, vec![merged(10.0, RED)]).expect("second");
    assert_eq!(span_at(&f, 0).element_count(), 1, "one fill");
    assert_eq!(plan.placed, vec![element(&f, 0, 0)]);
    f.session.undo();
    assert_eq!(
        span_at(&f, 0).element_count(),
        1,
        "the first square, as it was"
    );
    let Some(Content::Shape(first)) = span_at(&f, 0).element(0).cloned() else {
        panic!("a shape");
    };
    assert_eq!(first.path().len(), 5, "untouched by the undone join");
}

#[test]
fn a_merged_fill_of_another_colour_cuts_and_lands_beneath_the_drawing_objects() {
    let mut f = fixture();
    draw(&mut f, 0, vec![merged(0.0, RED)]).expect("merged");
    let object = Shape::rect(ShapeId::new(), 40.0, 0.0, 20.0, 20.0, RED).expect("object");
    draw(&mut f, 0, vec![object.clone()]).expect("object");
    let plan = draw(&mut f, 0, vec![merged(10.0, BLUE)]).expect("cut");
    let span = span_at(&f, 0);
    assert_eq!(span.element_count(), 3);
    assert_eq!(plan.placed, vec![element(&f, 0, 1)], "above the red piece");
    assert_eq!(
        span.element(2),
        Some(&Content::Shape(object)),
        "on top, whole"
    );
}

#[test]
fn drawing_on_a_held_frame_merges_with_the_copy_and_leaves_the_frames_before() {
    let mut f = fixture();
    let first = FrameSpan::new(0, NonZeroU32::new(10).expect("ten"), Content::Empty);
    f.session
        .apply(vec![flare_commands::Command::InsertSpan {
            scene: f.scene,
            layer: f.layer,
            span: first,
        }])
        .expect("keyframe");
    draw(&mut f, 0, vec![merged(0.0, RED)]).expect("first");
    let plan = draw(&mut f, 5, vec![merged(10.0, RED)]).expect("later");
    assert_eq!(span_at(&f, 0).element_count(), 1);
    assert_eq!(span_at(&f, 5).start(), 5, "a keyframe of its own");
    assert_eq!(span_at(&f, 5).element_count(), 1, "joined with the copy");
    assert_eq!(plan.placed, vec![element(&f, 5, 0)], "the joined fill");
}

#[test]
fn a_drawing_object_in_a_batch_with_merged_shapes_stays_an_object() {
    let mut f = fixture();
    draw(&mut f, 0, vec![merged(0.0, RED)]).expect("first");
    let object = Shape::rect(ShapeId::new(), 10.0, 0.0, 20.0, 20.0, RED).expect("object");
    let plan = draw(&mut f, 0, vec![object.clone(), merged(10.0, RED)]).expect("mixed");
    let span = span_at(&f, 0);
    assert_eq!(span.element_count(), 2, "one joined fill, one object");
    assert_eq!(
        span.element(1),
        Some(&Content::Shape(object)),
        "whole, on top"
    );
    assert_eq!(plan.placed, vec![element(&f, 0, 0), element(&f, 0, 1)]);
}

#[test]
fn a_tweened_keyframe_is_refused_as_for_any_drawing() {
    let mut f = fixture();
    draw(&mut f, 0, vec![merged(0.0, RED)]).expect("first");
    let tweened = span_at(&f, 0).with_tween(Tween::Shape);
    f.session
        .apply(vec![
            flare_commands::Command::RemoveSpan {
                scene: f.scene,
                layer: f.layer,
                start: 0,
            },
            flare_commands::Command::InsertSpan {
                scene: f.scene,
                layer: f.layer,
                span: tweened,
            },
        ])
        .expect("tween");
    assert_eq!(
        draw(&mut f, 0, vec![merged(10.0, RED)]),
        Err(DrawRefusal::Held)
    );
}

fn ink(a: (f64, f64), b: (f64, f64)) -> Shape {
    Shape::line(
        ShapeId::new(),
        a,
        b,
        flare_document::Stroke::new(1., RED).expect("stroke"),
    )
    .expect("line")
    .merged(true)
}

#[test]
fn crossing_and_t_joints_make_individually_editable_lines_in_one_step() {
    for (start, count) in [(-10., 4), (10., 3)] {
        let mut f = fixture();
        draw(&mut f, 0, vec![ink((0., 10.), (20., 10.))]).expect("base");
        let before = span_at(&f, 0);
        let plan = draw(&mut f, 0, vec![ink((10., start), (10., 20.))]).expect("cross");
        assert_eq!(plan.placed.len(), count - 2);
        let span = span_at(&f, 0);
        assert_eq!(span.elements().count(), count);
        for c in span.elements() {
            let Content::Shape(s) = c else { panic!("line") };
            assert!(s.path().iter().any(|p|matches!(p,flare_document::PathSegment::MoveTo(p)|flare_document::PathSegment::LineTo(p) if p.as_vec()==glamx::DVec2::splat(10.))));
        }
        f.session.undo();
        assert_eq!(span_at(&f, 0), before);
    }
}

#[test]
fn only_a_complete_cut_divides_a_fill() {
    for (end, count) in [(10., 2), (20., 3), (30., 3)] {
        let mut f = fixture();
        draw(&mut f, 0, vec![merged(0., BLUE)]).expect("fill");
        let plan = draw(&mut f, 0, vec![ink((0., 10.), (end, 10.))]).expect("stroke");
        assert_eq!(plan.placed[0].element, count - 1);
        assert_eq!(span_at(&f, 0).elements().count(), count);
    }
}

#[test]
fn touching_fills_and_straight_continuations_join_but_corners_remain() {
    let mut f = fixture();
    draw(&mut f, 0, vec![merged(0., BLUE), merged(20., BLUE)]).expect("touching");
    assert_eq!(span_at(&f, 0).elements().count(), 1);
    let plan = draw(
        &mut f,
        0,
        vec![
            ink((0., 40.), (10., 40.)),
            ink((10., 40.), (20., 40.)),
            ink((20., 40.), (20., 60.)),
        ],
    )
    .expect("corner");
    assert_eq!(plan.placed.len(), 2);
    assert_eq!(span_at(&f, 0).elements().count(), 3);
}

#[test]
fn a_fractional_crossing_is_not_mistaken_for_a_straight_continuation() {
    let mut f = fixture();
    let y = 250.6569865987188;
    draw(&mut f, 0, vec![ink((0., y), (16., y))]).expect("base");
    let plan = draw(&mut f, 0, vec![ink((8., -5.), (8., 1005.))]).expect("cross");
    assert_eq!(plan.placed.len(), 2);
    assert_eq!(span_at(&f, 0).elements().count(), 4);
}

#[test]
fn selecting_a_fill_includes_its_border_and_inside_ink_only() {
    let mut f = fixture();
    draw(
        &mut f,
        0,
        vec![
            merged(0., BLUE),
            ink((0., 0.), (20., 0.)),
            ink((5., 5.), (12., 14.)),
            ink((25., 0.), (28., 10.)),
        ],
    )
    .expect("draw");
    let selected =
        crate::selection::connected(f.session.document(), f.scene, at(&f, 0)).expect("fill");
    assert_eq!(
        selected.iter().map(|a| a.element).collect::<Vec<_>>(),
        vec![1, 2]
    );
}

/// Every shape of the first keyframe.
fn shapes_of(f: &Fixture) -> Vec<Shape> {
    span_at(f, 0)
        .elements()
        .filter_map(|c| match c {
            Content::Shape(shape) => Some(shape.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_line_across_a_varying_stroke_leaves_each_piece_its_part_of_the_profile() {
    let profile = flare_document::WidthProfile::new(vec![
        flare_document::WidthPoint::new(0.0, 0.0, 0.0),
        flare_document::WidthPoint::new(1.0, 1.0, 1.0),
    ])
    .expect("profile");
    let mut f = fixture();
    let varying = ink((0., 10.), (20., 10.)).with_width(profile);
    draw(&mut f, 0, vec![varying]).expect("base");
    draw(&mut f, 0, vec![ink((10., 0.), (10., 20.))]).expect("cross");
    let ends: Vec<_> = shapes_of(&f)
        .iter()
        .filter_map(|s| s.width().map(|w| (w.at(0.0).0, w.at(1.0).0)))
        .collect();
    assert_eq!(ends.len(), 2, "both halves still vary");
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(near(ends[0].0, 0.0) && near(ends[0].1, 0.5), "{ends:?}");
    assert!(near(ends[1].0, 0.5) && near(ends[1].1, 1.0), "{ends:?}");
}

#[test]
fn a_line_across_a_broken_apart_shape_keeps_its_fill_and_its_outline() {
    let mut f = fixture();
    let stroke = flare_document::Stroke::new(1., RED).expect("stroke");
    let object = Shape::rect(ShapeId::new(), 0., 0., 20., 20., BLUE)
        .expect("rect")
        .with_stroke(stroke);
    draw(&mut f, 0, vec![object]).expect("object");
    let commands = crate::grouping::merge_drawing_object(f.session.document(), f.scene, at(&f, 0))
        .expect("breaks apart");
    f.session.apply(commands).expect("apply");
    let whole = shapes_of(&f);
    assert_eq!(whole.len(), 1, "one shape with a fill and an outline");
    assert!(whole[0].stroke().is_some() && !whole[0].fill_is_invisible());
    draw(&mut f, 0, vec![ink((10., -5.), (10., 25.))]).expect("cross");
    let (fills, lines): (Vec<_>, Vec<_>) = shapes_of(&f)
        .into_iter()
        .partition(|s| !s.fill_is_invisible());
    assert_eq!(fills.len(), 2, "the fill in two halves");
    assert!(fills.iter().all(|s| s.fill() == BLUE));
    assert!(lines.len() >= 4, "the outline and the new line, divided");
}
