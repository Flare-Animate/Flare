//! A bent outline stays smooth, a bend's inside folds without crossing itself, and a grid's
//! handles curve its lines.

#![allow(clippy::expect_used)]

use flare_core::{DocumentPoint, Rgba8, ShapeId};
use glamx::{DAffine2, DVec2};

use super::*;
use crate::shape::{PathSegment, Shape};

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

/// A thick bar 200 long and 60 high along a bend line through its middle, bent into an arch.
fn arch() -> (Shape, Deformer) {
    let bar = Shape::new(
        ShapeId::new(),
        vec![
            PathSegment::MoveTo(point(0.0, -30.0)),
            PathSegment::LineTo(point(200.0, -30.0)),
            PathSegment::LineTo(point(200.0, 30.0)),
            PathSegment::LineTo(point(0.0, 30.0)),
            PathSegment::Close,
        ],
        Rgba8::opaque(232, 69, 60),
    )
    .expect("bar");
    let line = Bend::straight(DVec2::ZERO, DVec2::new(200.0, 0.0), 3).expect("line");
    let arch = Deformer::Bend(line)
        .with_points(vec![
            DVec2::new(40.0, 60.0),
            DVec2::new(100.0, -40.0),
            DVec2::new(160.0, 60.0),
        ])
        .expect("arch");
    (bar, arch)
}

#[test]
fn a_bent_outline_turns_smoothly_from_piece_to_piece() {
    let (bar, arch) = arch();
    let bent = deform_shape(&bar, DAffine2::IDENTITY, &arch.mapper()).expect("bent");
    let mut previous: Option<(DVec2, DVec2)> = None;
    let mut sharp = 0;
    for segment in bent.path() {
        match segment {
            PathSegment::MoveTo(p) => previous = Some((p.as_vec(), DVec2::ZERO)),
            PathSegment::CubicTo(c1, c2, p) => {
                if let Some((start, leaving)) = previous {
                    let entering = c1.as_vec() - start;
                    if leaving.length() > 1e-6 && entering.length() > 1e-6 {
                        let turn = leaving.normalize().angle_to(entering.normalize()).abs();
                        if turn > 0.1 {
                            sharp += 1;
                        }
                    }
                }
                previous = Some((p.as_vec(), p.as_vec() - c2.as_vec()));
            }
            _ => previous = None,
        }
    }
    // Only the bar's four corners turn sharply; every other joint is smooth.
    assert!(sharp <= 4, "{sharp} sharp turns");
}

#[test]
fn the_inside_of_a_tight_bend_folds_without_crossing_itself() {
    let (_, arch) = arch();
    let mapper = arch.mapper();
    // Down from the line under the arch's top: deeper points stay in order, so the inside makes
    // no loop (a hole or a spike once filled). Past the curve's centre they fold into the
    // crease, which moves down faster than they do, as the two sides of the arch meet lower.
    let mut last = mapper.map(DVec2::new(100.0, 0.0));
    let mut last_depth = 0.0;
    for k in 1..=30 {
        let p = mapper.map(DVec2::new(100.0, f64::from(k) * 2.0));
        let depth = p.distance(mapper.map(DVec2::new(100.0, 0.0)));
        assert!(depth >= last_depth - 1e-9, "depth went back at {k}");
        assert!(p.distance(last) < 6.0, "a jump at {k}");
        last = p;
        last_depth = depth;
    }
}

#[test]
fn a_grid_with_the_handles_it_shows_bends_as_before_and_its_own_handles_curve_it() {
    let grid = Grid::new(DVec2::ZERO, DVec2::new(100.0, 100.0), 3, 3)
        .expect("grid")
        .with_points({
            let mut points = Grid::new(DVec2::ZERO, DVec2::new(100.0, 100.0), 3, 3)
                .expect("grid")
                .rest_points();
            points[4] = DVec2::new(60.0, 40.0);
            points
        })
        .expect("posed");
    let same = grid
        .clone()
        .with_handles(grid.shown_handles().into_iter().map(Some).collect())
        .expect("handles");
    for p in [
        DVec2::new(10.0, 20.0),
        DVec2::new(55.0, 45.0),
        DVec2::new(90.0, 75.0),
    ] {
        assert!(grid.map(p).distance(same.map(p)) < 1e-9, "{p:?}");
    }
    // The top middle point's right handle pulled up curves the top edge up beside it.
    let mut handles = grid.handles();
    let mut top = grid.shown_handles()[1];
    top.right = DVec2::new(15.0, -30.0);
    handles[1] = Some(top);
    let curved = grid.clone().with_handles(handles).expect("curved");
    let edge = DVec2::new(65.0, 0.0);
    assert!(curved.map(edge).y < grid.map(edge).y - 5.0);
    // The points themselves stay where they are.
    assert!(
        curved
            .map(DVec2::new(50.0, 0.0))
            .distance(grid.map(DVec2::new(50.0, 0.0)))
            < 1e-9
    );
    assert!(!curved.rest().handles().iter().any(Option::is_some));
    assert_ne!(
        Deformer::Grid(curved).fingerprint(),
        Deformer::Grid(grid).fingerprint()
    );
}

#[test]
fn the_inside_of_a_tight_bend_meets_in_a_crease() {
    let (_, arch) = arch();
    let mapper = arch.mapper();
    // Either side of the arch's middle, deep inside, lands on the same point: a crease, not a
    // rounded hole.
    let (left, right) = (
        mapper.map(DVec2::new(97.0, 28.0)),
        mapper.map(DVec2::new(103.0, 28.0)),
    );
    assert!(left.distance(right) < 0.5, "{left:?} and {right:?}");
    // Nearer the line they stay apart, as drawn.
    let (left, right) = (
        mapper.map(DVec2::new(97.0, 2.0)),
        mapper.map(DVec2::new(103.0, 2.0)),
    );
    assert!(left.distance(right) > 2.0, "{left:?} and {right:?}");
}
