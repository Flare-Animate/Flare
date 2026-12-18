#![allow(clippy::expect_used)]

use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, Document, PathSegment, Shape, Stroke};
use glamx::DVec2;

use super::*;
use crate::drawing::{DrawPlan, Target};
use crate::test_support::*;

const YELLOW: Rgba8 = Rgba8::opaque(255, 220, 0);
const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);
const BLACK: Rgba8 = Rgba8::opaque(0, 0, 0);

fn rect(x: f64, y: f64, w: f64, h: f64, color: Rgba8) -> Shape {
    Shape::rect(ShapeId::new(), x, y, w, h, color)
        .expect("rect")
        .merged(true)
}

/// The yellow square from 0 to 100, as Merge Drawing keeps it: a fill, and its black outline
/// on top as a line of its own.
fn square() -> Vec<Content> {
    let fill = rect(0.0, 0.0, 100.0, 100.0, YELLOW);
    let line = Shape::new(ShapeId::new(), fill.path().to_vec(), Rgba8::TRANSPARENT)
        .expect("line")
        .with_stroke(Stroke::new(4.0, BLACK).expect("stroke"))
        .merged(true);
    vec![Content::Shape(fill), Content::Shape(line)]
}

/// A blue stroke across the square and out both sides, from x = -50 to 150 at y = 40 to 60.
fn across() -> Shape {
    rect(-50.0, 40.0, 200.0, 20.0, BLUE)
}

fn points(shape: &Shape) -> Vec<Vec<DVec2>> {
    let mut out: Vec<Vec<DVec2>> = Vec::new();
    for segment in shape.path() {
        match segment {
            PathSegment::MoveTo(p) => out.push(vec![p.as_vec()]),
            PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                if let Some(last) = out.last_mut() {
                    last.push(p.as_vec());
                }
            }
            PathSegment::Close => {}
        }
    }
    out
}

fn covers(shape: &Shape, at: (f64, f64)) -> bool {
    let (x, y) = at;
    let mut inside = false;
    for contour in points(shape) {
        for i in 0..contour.len() {
            let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
            if (a.y > y) != (b.y > y) && x < a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
    }
    inside
}

/// The colour of the topmost fill at `at`, if any.
fn color_at(elements: &[Content], at: (f64, f64)) -> Option<Rgba8> {
    elements.iter().rev().find_map(|element| match element {
        Content::Shape(s) if !s.fill_is_invisible() && covers(s, at) => Some(s.fill()),
        _ => None,
    })
}

#[test]
fn behind_paints_only_where_the_layer_is_empty_and_leaves_the_square_and_its_line_whole() {
    let painted = paint_in_mode(
        square(),
        vec![(across(), DVec2::new(-50.0, 50.0))],
        BrushMode::Behind,
    );
    assert!(!painted.placed.is_empty());
    assert_eq!(color_at(&painted.elements, (-30.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&painted.elements, (130.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&painted.elements, (50.0, 50.0)), Some(YELLOW));
    // Not over the outline, which is 4 wide: the paint stops 2 short of the square.
    assert_eq!(color_at(&painted.elements, (-1.0, 50.0)), None);
    let line = painted
        .elements
        .iter()
        .filter_map(|e| match e {
            Content::Shape(s) => s.stroke(),
            _ => None,
        })
        .count();
    assert_eq!(line, 1, "the outline is not cut");
}

#[test]
fn inside_paints_only_within_the_fill_it_starts_in_and_takes_that_part_of_it() {
    let painted = paint_in_mode(
        square(),
        vec![(across(), DVec2::new(50.0, 50.0))],
        BrushMode::Inside,
    );
    assert!(!painted.placed.is_empty());
    assert_eq!(color_at(&painted.elements, (50.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&painted.elements, (50.0, 20.0)), Some(YELLOW));
    assert_eq!(color_at(&painted.elements, (-30.0, 50.0)), None);
    assert_eq!(color_at(&painted.elements, (130.0, 50.0)), None);
    // Under the line: the paint stops 2 inside the square.
    assert_eq!(color_at(&painted.elements, (1.0, 50.0)), Some(YELLOW));
    // Merge Drawing: the yellow lost what the blue covers, so the two fills do not overlap.
    let yellow: Vec<&Shape> = painted
        .elements
        .iter()
        .filter_map(|e| match e {
            Content::Shape(s) if s.fill() == YELLOW => Some(s),
            _ => None,
        })
        .collect();
    assert!(yellow.iter().all(|s| !covers(s, (50.0, 50.0))));
}

#[test]
fn inside_started_on_the_empty_stage_paints_as_behind() {
    let painted = paint_in_mode(
        square(),
        vec![(across(), DVec2::new(-40.0, 50.0))],
        BrushMode::Inside,
    );
    assert_eq!(color_at(&painted.elements, (-30.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&painted.elements, (50.0, 50.0)), Some(YELLOW));
}

#[test]
fn inside_a_drawing_object_paints_an_object_just_above_it() {
    let object = rect(0.0, 0.0, 100.0, 100.0, YELLOW).merged(false);
    let other = rect(300.0, 0.0, 10.0, 10.0, BLACK).merged(false);
    let painted = paint_in_mode(
        vec![Content::Shape(object), Content::Shape(other)],
        vec![(across().merged(false), DVec2::new(50.0, 50.0))],
        BrushMode::Inside,
    );
    assert_eq!(painted.placed, vec![1]);
    assert_eq!(painted.elements.len(), 3);
    assert_eq!(color_at(&painted.elements, (50.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&painted.elements, (130.0, 50.0)), None);
}

#[test]
fn the_modes_are_read_by_name() {
    assert_eq!(BrushMode::from_key(" Behind "), Some(BrushMode::Behind));
    assert_eq!(BrushMode::from_key("inside"), Some(BrushMode::Inside));
    assert_eq!(BrushMode::from_key("fills"), None);
    for mode in BrushMode::ALL {
        assert_eq!(BrushMode::from_key(mode.key()), Some(mode));
    }
}

fn keyframe(f: &Fixture) -> Vec<Content> {
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    let span = layer.span_at(0).expect("keyframe");
    (0..span.element_count())
        .filter_map(|i| span.element(i).cloned())
        .collect()
}

fn draw(f: &Fixture, shape: Shape, start: (f64, f64), mode: BrushMode) -> Option<DrawPlan> {
    let document: &Document = f.session.document();
    draw_in_mode(
        document,
        f.scene,
        Target::Layer(f.layer),
        0,
        None,
        vec![(shape, DVec2::new(start.0, start.1))],
        mode,
        "Layer 1",
    )
    .expect("drawn")
}

#[test]
fn a_stroke_in_a_mode_is_one_undo_step_and_one_with_nothing_left_changes_nothing() {
    let mut f = fixture();
    let plan = draw(
        &f,
        rect(0.0, 0.0, 100.0, 100.0, YELLOW),
        (5.0, 5.0),
        BrushMode::Normal,
    )
    .expect("square");
    f.session.apply(plan.commands).expect("square");
    let plan = draw(&f, across(), (50.0, 50.0), BrushMode::Inside).expect("painted");
    f.session.apply(plan.commands).expect("painted");
    let after = keyframe(&f);
    assert_eq!(color_at(&after, (50.0, 50.0)), Some(BLUE));
    assert_eq!(color_at(&after, (-30.0, 50.0)), None);
    assert!(f.session.undo());
    assert_eq!(color_at(&keyframe(&f), (50.0, 50.0)), Some(YELLOW));
    // Behind, wholly over the square: nothing of it is left to paint.
    let inner = rect(20.0, 20.0, 10.0, 10.0, BLUE);
    assert!(draw(&f, inner, (25.0, 25.0), BrushMode::Behind).is_none());
}
