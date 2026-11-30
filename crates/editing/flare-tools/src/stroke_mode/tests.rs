#![allow(clippy::expect_used)]

use emath::Pos2;
use flare_core::Rgba8;
use flare_document::{PathSegment, Stroke};

use super::*;

fn wobble() -> Vec<Pos2> {
    (0..40)
        .map(|i| Pos2::new(i as f32 * 5.0, if i % 2 == 0 { 0.0 } else { 3.0 }))
        .collect()
}

fn stroke() -> Stroke {
    Stroke::new(2.0, Rgba8::opaque(0, 0, 0)).expect("stroke")
}

fn kinds(path: &[PathSegment]) -> (usize, usize) {
    let cubics = path
        .iter()
        .filter(|s| matches!(s, PathSegment::CubicTo(..)))
        .count();
    let lines = path
        .iter()
        .filter(|s| matches!(s, PathSegment::LineTo(_)))
        .count();
    (lines, cubics)
}

#[test]
fn smooth_makes_curves_straighten_makes_few_lines_and_ink_keeps_more() {
    let drag = wobble();
    let smooth = pencil_path(PencilMode::Smooth, &drag, 2.0).expect("smooth");
    let straight = pencil_path(PencilMode::Straighten, &drag, 2.0).expect("straight");
    let ink = pencil_path(PencilMode::Ink, &drag, 2.0).expect("ink");
    assert!(kinds(&smooth).1 > 0);
    let (lines, cubics) = kinds(&straight);
    assert_eq!(cubics, 0, "straight pieces only");
    assert!(lines >= 1);
    let (ink_lines, ink_cubics) = kinds(&ink);
    assert_eq!(ink_cubics, 0);
    assert!(ink_lines > lines, "ink keeps more of the drag");
}

#[test]
fn a_click_or_a_bad_point_draws_nothing_and_a_huge_drag_is_refused() {
    let one = [Pos2::new(1.0, 1.0)];
    assert!(pencil_path(PencilMode::Smooth, &one, 2.0).is_none());
    let bad = [Pos2::new(0.0, 0.0), Pos2::new(f32::NAN, 1.0)];
    assert!(pencil_path(PencilMode::Ink, &bad, 2.0).is_none());
    let huge = vec![Pos2::ZERO; MAX_POINTS + 1];
    assert!(pencil_path(PencilMode::Straighten, &huge, 2.0).is_none());
    assert!(line_shape(Pos2::ZERO, Pos2::ZERO, false, stroke(), false).is_none());
}

#[test]
fn shapes_are_open_lines_and_keep_whether_they_merge() {
    let drawn = pencil_shape(PencilMode::Smooth, &wobble(), 2.0, stroke(), true).expect("shape");
    assert!(drawn.is_merged());
    let object = pencil_shape(PencilMode::Smooth, &wobble(), 2.0, stroke(), false).expect("shape");
    assert!(!object.is_merged());
    let line = line_shape(Pos2::ZERO, Pos2::new(10.0, 3.0), true, stroke(), false).expect("line");
    let PathSegment::LineTo(end) = line.path()[1] else {
        panic!("a line");
    };
    assert_eq!(
        (end.as_vec().x, end.as_vec().y),
        (10.0, 0.0),
        "Shift holds it level"
    );
}

#[test]
fn names_parse_and_map_to_styles() {
    for mode in PencilMode::ALL {
        assert_eq!(PencilMode::parse(mode.name()), Some(mode));
    }
    assert_eq!(PencilMode::parse(" SMOOTH "), Some(PencilMode::Smooth));
    assert_eq!(PencilMode::parse("wavy"), None);
    assert_eq!(PencilMode::Straighten.style(), StrokeStyle::Straight);
    assert_eq!(PencilMode::Ink.style(), StrokeStyle::Ink);
    let names: Vec<_> = StrokeStyle::ALL.map(StrokeStyle::name).to_vec();
    assert_eq!(names, ["straight", "smooth", "ink", "brush"]);
}

#[test]
fn the_preview_shows_the_points_the_mode_keeps() {
    let drag = wobble();
    let straight = pencil_preview(PencilMode::Straighten, &drag, 2.0);
    let ink = pencil_preview(PencilMode::Ink, &drag, 2.0);
    let smooth = pencil_preview(PencilMode::Smooth, &drag, 2.0);
    assert!(straight.len() < ink.len());
    assert!(
        smooth.len() > straight.len(),
        "a curve is flattened to many pieces"
    );
    assert!(pencil_preview(PencilMode::Ink, &[], 2.0).is_empty());
}
