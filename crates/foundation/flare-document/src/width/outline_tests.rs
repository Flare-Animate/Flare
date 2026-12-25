#![allow(clippy::expect_used)]
use glamx::DVec2;

use super::outline::variable_outline;
use super::tests::pt;
use super::*;
use crate::shape::PathSegment;

/// The winding number of the outline around `p`: non-zero inside, the fill rule renderers use.
fn winding(outline: &[PathSegment], p: DVec2) -> i32 {
    let mut total = 0;
    let mut first: Option<DVec2> = None;
    let mut prev: Option<DVec2> = None;
    let mut edges = Vec::new();
    for seg in outline {
        match *seg {
            PathSegment::MoveTo(q) => {
                if let (Some(f), Some(last)) = (first, prev) {
                    edges.push((last, f));
                }
                first = Some(q.as_vec());
                prev = Some(q.as_vec());
            }
            PathSegment::LineTo(q) => {
                let q = q.as_vec();
                if let Some(last) = prev {
                    edges.push((last, q));
                }
                prev = Some(q);
            }
            PathSegment::Close => {
                if let (Some(f), Some(last)) = (first, prev) {
                    edges.push((last, f));
                }
                prev = first;
            }
            PathSegment::CubicTo(..) => panic!("outlines are polygons"),
        }
    }
    for (a, b) in edges {
        let cross = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y && b.y > p.y && cross > 0.0 {
            total += 1;
        } else if b.y <= p.y && a.y > p.y && cross < 0.0 {
            total -= 1;
        }
    }
    total
}

fn inside(outline: &[PathSegment], x: f64, y: f64) -> bool {
    winding(outline, DVec2::new(x, y)) != 0
}

fn line(x1: f64) -> Vec<PathSegment> {
    vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(x1, 0.0)),
    ]
}

fn constant(factor: f32) -> WidthProfile {
    WidthProfile::new(vec![
        WidthPoint::new(0.0, factor, factor),
        WidthPoint::new(1.0, factor, factor),
    ])
    .expect("varies")
}

#[test]
fn a_constant_width_is_a_band_of_that_width_on_both_sides() {
    let outline = variable_outline(&line(100.0), 1.0, &constant(2.0), true).expect("an outline");
    assert!(
        inside(&outline, 50.0, 1.9) && inside(&outline, 50.0, -1.9),
        "a half-width of two each way"
    );
    assert!(!inside(&outline, 50.0, 2.5) && !inside(&outline, 50.0, -2.5));
    assert!(inside(&outline, 50.0, 0.0));
}

#[test]
fn a_taper_narrows_toward_its_ends_and_a_one_sided_width_stays_on_its_side() {
    let outline = variable_outline(
        &line(100.0),
        2.0,
        &ProfilePreset::TaperBoth.profile().expect("a profile"),
        true,
    )
    .expect("an outline");
    assert!(
        inside(&outline, 50.0, 1.9) && inside(&outline, 50.0, -1.9),
        "full width at the peak"
    );
    assert!(!inside(&outline, 1.0, 1.5), "thin near the start");
    assert!(!inside(&outline, 99.0, -1.5), "thin near the end");
    // Heading right, the left of the stage is up, which is negative y on a y-down stage.
    let one_sided = WidthProfile::new(vec![
        WidthPoint::new(0.0, 2.0, 0.0),
        WidthPoint::new(1.0, 2.0, 0.0),
    ])
    .expect("varies");
    let outline = variable_outline(&line(100.0), 1.0, &one_sided, false).expect("an outline");
    assert!(inside(&outline, 50.0, -1.5), "the left side has its width");
    assert!(!inside(&outline, 50.0, 1.5), "the right side has none");
    assert!(
        !inside(&outline, 50.0, 0.5),
        "nothing spills across the line"
    );
}

#[test]
fn round_ends_reach_past_the_end_and_butt_ends_do_not() {
    let round = variable_outline(&line(100.0), 1.0, &constant(2.0), true).expect("an outline");
    let butt = variable_outline(&line(100.0), 1.0, &constant(2.0), false).expect("an outline");
    // Off the centre line: a point exactly on it sits on the seam of the two half-discs.
    assert!(
        inside(&round, -0.5, 0.3),
        "a round end is a disc past the point"
    );
    assert!(!inside(&butt, -0.5, 0.3), "a butt end stops at the point");
    assert!(!inside(&round, -2.5, 0.3), "and reaches only its radius");
}

#[test]
fn a_closed_outline_strokes_its_edge_not_its_inside() {
    let square = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(40.0, 0.0)),
        PathSegment::LineTo(pt(40.0, 40.0)),
        PathSegment::LineTo(pt(0.0, 40.0)),
        PathSegment::Close,
    ];
    let outline = variable_outline(&square, 1.0, &constant(1.5), true).expect("an outline");
    assert!(inside(&outline, 20.0, 0.5), "on the edge");
    assert!(inside(&outline, 40.5, 20.0), "on the far edge");
    assert!(!inside(&outline, 20.0, 20.0), "the middle is not stroked");
}

#[test]
fn an_outline_too_large_to_make_is_refused_and_empty_paths_are_nothing() {
    let mut big = Vec::new();
    for k in 0..10 {
        let y = f64::from(k) * 100.0;
        big.push(PathSegment::MoveTo(pt(0.0, y)));
        big.push(PathSegment::LineTo(pt(5000.0, y)));
    }
    assert!(
        variable_outline(&big, 1.0, &constant(2.0), true).is_none(),
        "over the sample budget"
    );
    assert!(variable_outline(&[], 1.0, &constant(2.0), true).is_none());
    assert!(
        variable_outline(&line(10.0), 0.0, &constant(2.0), true).is_none(),
        "no width, no outline"
    );
}
