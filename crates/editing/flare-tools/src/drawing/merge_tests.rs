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
