#![allow(clippy::expect_used)]

use super::*;
use crate::common::cut::subpaths;
use crate::ops::find_span;
use crate::test_support::*;
use flare_core::ShapeId;
use flare_document::{Content, FrameSpan, PathSegment, Shape, Stroke};
use std::num::NonZeroU32;

const BLUE: Rgba8 = Rgba8::new(0, 0, 255, 255);

/// The area a shape's fill covers, by the shoelace formula over its flattened loops, holes
/// counted as the loops are (they are opposite in sign, so they subtract).
fn area_of(shape: &Shape) -> f64 {
    subpaths(shape.path())
        .iter()
        .map(|(contour, _)| {
            let n = contour.len();
            (0..n)
                .map(|i| {
                    let (a, b) = (contour[i], contour[(i + 1) % n]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                / 2.0
        })
        .sum::<f64>()
        .abs()
}

fn shape_at(f: &Fixture, element: usize) -> Shape {
    let span = find_span(f.session.document(), f.scene, at(f, 0)).expect("span");
    match span.element(element).expect("element") {
        Content::Shape(shape) => shape.clone(),
        other => panic!("a shape, not {other:?}"),
    }
}

/// The elements of the keyframe at 0; none when the keyframe is gone.
fn element_count(f: &Fixture) -> usize {
    find_span(f.session.document(), f.scene, at(f, 0)).map_or(0, |span| span.element_count())
}

/// A 10 by 10 filled square at the origin, the only element of the keyframe at 0.
fn square() -> Fixture {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 10.0, 10.0));
    f
}

/// An open line of width 4 from (0, 0) to (100, 0), with no fill.
fn line() -> Fixture {
    let mut f = fixture();
    let segments = vec![
        PathSegment::MoveTo(flare_core::DocumentPoint::new(0.0, 0.0).expect("point")),
        PathSegment::LineTo(flare_core::DocumentPoint::new(100.0, 0.0).expect("point")),
    ];
    let shape = Shape::new(ShapeId::new(), segments, Rgba8::TRANSPARENT)
        .expect("shape")
        .with_stroke(Stroke::new(4.0, BLUE).expect("stroke"));
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)),
    );
    f
}

fn apply(f: &mut Fixture, op: Grow) -> Result<(), GrowError> {
    let targets = [element(f, 0, 0)];
    let commands = grow_selection(f.session.document(), f.scene, &targets, op)?;
    f.session.apply(commands).expect("apply");
    Ok(())
}

#[test]
fn expanding_a_square_grows_it_by_its_distance_with_round_corners() {
    let mut f = square();
    apply(
        &mut f,
        Grow::Expand {
            distance: 2.0,
            inset: false,
        },
    )
    .expect("expands");
    // A square 10 by 10 grown by 2: its area plus the four sides and a round cap of radius 2.
    let expected = 100.0 + 4.0 * 10.0 * 2.0 + std::f64::consts::PI * 4.0;
    let got = area_of(&shape_at(&f, 0));
    assert!(
        (got - expected).abs() < expected * 0.02,
        "{got} vs {expected}"
    );
}

#[test]
fn insetting_a_square_shrinks_it_to_the_square_inside_the_band() {
    let mut f = square();
    apply(
        &mut f,
        Grow::Expand {
            distance: 2.0,
            inset: true,
        },
    )
    .expect("insets");
    let got = area_of(&shape_at(&f, 0));
    assert!((got - 36.0).abs() < 0.5, "{got}");
}

#[test]
fn an_inset_larger_than_the_fill_removes_it_and_a_line_it_had_stays() {
    let mut f = square();
    apply(
        &mut f,
        Grow::Expand {
            distance: 6.0,
            inset: true,
        },
    )
    .expect("removes");
    assert_eq!(element_count(&f), 0, "nothing is left of the fill");
}

#[test]
fn a_selection_with_no_fill_to_expand_says_so_and_changes_nothing() {
    let mut f = line();
    let err = apply(
        &mut f,
        Grow::Expand {
            distance: 2.0,
            inset: false,
        },
    )
    .expect_err("refused");
    assert_eq!(err, GrowError::NothingToDo("expand"));
    assert_eq!(element_count(&f), 1);
}

#[test]
fn a_distance_or_step_count_out_of_range_is_refused_before_any_work() {
    let f = square();
    let targets = [element(&f, 0, 0)];
    let refused = |op| grow_selection(f.session.document(), f.scene, &targets, op);
    assert_eq!(
        refused(Grow::Expand {
            distance: 0.0,
            inset: false
        }),
        Err(GrowError::Distance)
    );
    assert_eq!(
        refused(Grow::Expand {
            distance: f64::NAN,
            inset: false
        }),
        Err(GrowError::Distance)
    );
    assert_eq!(
        refused(Grow::Soften {
            distance: 2.0,
            steps: 0,
            inset: false
        }),
        Err(GrowError::Steps)
    );
    assert_eq!(
        refused(Grow::Soften {
            distance: 2.0,
            steps: MAX_STEPS + 1,
            inset: false
        }),
        Err(GrowError::Steps)
    );
}

#[test]
fn softening_makes_the_core_and_one_band_per_step_with_the_faintest_outermost() {
    let mut f = square();
    apply(
        &mut f,
        Grow::Soften {
            distance: 4.0,
            steps: 4,
            inset: false,
        },
    )
    .expect("softens");
    // The core and four bands: five elements, the core on top.
    assert_eq!(element_count(&f), 5);
    let core = shape_at(&f, 4);
    assert_eq!(core.fill().a, 255, "the core keeps the fill's alpha");
    assert!((area_of(&core) - 100.0).abs() < 0.5);
    // Bottom first: the outermost band is the faintest, the one next to the core the strongest.
    let alphas: Vec<u8> = (0..4).map(|i| shape_at(&f, i).fill().a).collect();
    assert!(alphas.windows(2).all(|w| w[0] < w[1]), "{alphas:?}");
    assert_eq!(
        alphas[0], 51,
        "the outermost band of four is a fifth of the alpha"
    );
}

#[test]
fn a_line_becomes_a_filled_outline_of_its_width_in_its_colour() {
    let mut f = line();
    apply(&mut f, Grow::LinesToFills).expect("converts");
    assert_eq!(element_count(&f), 1);
    let outline = shape_at(&f, 0);
    assert!(
        outline.stroke().is_none(),
        "the outline has no line of its own"
    );
    assert_eq!(outline.fill(), BLUE);
    // A 100 long, 4 wide line with round ends: its rectangle plus a disc of radius 2.
    let expected = 100.0 * 4.0 + std::f64::consts::PI * 4.0;
    let got = area_of(&outline);
    assert!(
        (got - expected).abs() < expected * 0.02,
        "{got} vs {expected}"
    );
}

#[test]
fn a_filled_line_keeps_its_fill_without_the_line_and_the_outline_lies_over_it() {
    let mut f = square();
    // Give the square a line too.
    let mut shape = shape_at(&f, 0);
    shape = shape.with_stroke(Stroke::new(2.0, BLUE).expect("stroke"));
    f.session
        .apply(replace_span_commands(&f, shape))
        .expect("apply");
    apply(&mut f, Grow::LinesToFills).expect("converts");
    assert_eq!(element_count(&f), 2);
    assert!(shape_at(&f, 0).stroke().is_none(), "the fill keeps no line");
    assert_eq!(
        shape_at(&f, 1).fill(),
        BLUE,
        "the outline is in the line's colour"
    );
}

#[test]
fn a_shape_with_neither_a_fill_nor_a_line_has_nothing_to_convert() {
    let mut f = fixture();
    let segments = vec![
        PathSegment::MoveTo(flare_core::DocumentPoint::new(0.0, 0.0).expect("point")),
        PathSegment::LineTo(flare_core::DocumentPoint::new(9.0, 0.0).expect("point")),
    ];
    let shape = Shape::new(ShapeId::new(), segments, Rgba8::TRANSPARENT).expect("shape");
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)),
    );
    assert_eq!(
        apply(&mut f, Grow::LinesToFills),
        Err(GrowError::NothingToDo("lines"))
    );
}

#[test]
fn a_fill_too_intricate_to_work_on_at_once_is_refused_and_changes_nothing() {
    // A zig-zag of more edges than one band may be made of.
    let mut f = fixture();
    let mut path = vec![PathSegment::MoveTo(
        flare_core::DocumentPoint::new(0.0, 0.0).expect("p"),
    )];
    for i in 0..30_000 {
        let x = if i % 2 == 0 { 10.0 } else { 0.0 };
        path.push(PathSegment::LineTo(
            flare_core::DocumentPoint::new(x, i as f64).expect("p"),
        ));
    }
    path.push(PathSegment::Close);
    let shape = Shape::new(ShapeId::new(), path, BLUE).expect("shape");
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape)),
    );
    let err = apply(
        &mut f,
        Grow::Expand {
            distance: 1.0,
            inset: false,
        },
    )
    .expect_err("too much");
    assert_eq!(err, GrowError::TooIntricate);
    assert_eq!(element_count(&f), 1, "the drawing is as it was");
}

/// The commands that give the shape at element 0 the new shape `shape`, for setting up a test.
fn replace_span_commands(f: &Fixture, shape: Shape) -> Vec<flare_commands::Command> {
    let at = element(f, 0, 0);
    crate::common::replace_element(f.session.document(), f.scene, at, Content::Shape(shape))
        .expect("replaced")
}

#[test]
fn a_varying_line_converts_to_its_variable_outline() {
    use flare_document::{ProfilePreset, WidthProfile};
    let line = |profile: Option<WidthProfile>| {
        let path = vec![
            PathSegment::MoveTo(flare_core::DocumentPoint::new(0.0, 0.0).expect("point")),
            PathSegment::LineTo(flare_core::DocumentPoint::new(100.0, 0.0).expect("point")),
        ];
        let shape = Shape::new(ShapeId::new(), path, BLUE)
            .expect("line")
            .with_stroke(Stroke::new(4.0, BLUE).expect("stroke"));
        match profile {
            Some(profile) => shape.with_width(profile),
            None => shape,
        }
    };
    let taper = super::lines_to_fills(&line(ProfilePreset::TaperBoth.profile()))
        .expect("converts")
        .expect("fills");
    let outline = taper.last().expect("outline");
    assert!(
        outline.stroke().is_none() && outline.fill() == BLUE,
        "a filled outline in the colour"
    );
    // The pieces overlap, so the test asks where the fill is, not how much area it covers: the
    // wide middle is filled, and the thin end is not.
    let inside = |x: f64, y: f64| {
        let mut crossings = 0;
        let (mut first, mut prev) = (None::<(f64, f64)>, None::<(f64, f64)>);
        let mut edges = Vec::new();
        for seg in outline.path() {
            match *seg {
                PathSegment::MoveTo(p) => {
                    if let (Some(f), Some(l)) = (first, prev) {
                        edges.push((l, f));
                    }
                    first = Some((p.as_vec().x, p.as_vec().y));
                    prev = first;
                }
                PathSegment::LineTo(p) => {
                    let q = (p.as_vec().x, p.as_vec().y);
                    if let Some(l) = prev {
                        edges.push((l, q));
                    }
                    prev = Some(q);
                }
                PathSegment::Close => {
                    if let (Some(f), Some(l)) = (first, prev) {
                        edges.push((l, f));
                    }
                    prev = first;
                }
                PathSegment::CubicTo(..) => {}
            }
        }
        for ((ax, ay), (bx, by)) in edges {
            let cross = (bx - ax) * (y - ay) - (x - ax) * (by - ay);
            if ay <= y && by > y && cross > 0.0 {
                crossings += 1;
            } else if by <= y && ay > y && cross < 0.0 {
                crossings -= 1;
            }
        }
        crossings != 0
    };
    assert!(inside(50.0, 1.5), "the wide middle is filled");
    assert!(!inside(5.0, 1.5), "the thin end is not");
}
