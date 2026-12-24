#![allow(clippy::expect_used)]

use flare_core::DocumentPoint;
use glamx::{DAffine2, DVec2};

use super::*;
use crate::shape::PathSegment;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite test point")
}

fn rest() -> Bounds {
    Bounds::new(DVec2::new(10.0, 20.0), DVec2::new(110.0, 70.0))
}

/// A rounded-ish outline: a rectangle, then a cubic loop, then a closed triangle.
fn outline() -> Vec<PathSegment> {
    vec![
        PathSegment::MoveTo(p(10.0, 20.0)),
        PathSegment::LineTo(p(110.0, 20.0)),
        PathSegment::CubicTo(p(120.0, 40.0), p(120.0, 60.0), p(110.0, 70.0)),
        PathSegment::LineTo(p(10.0, 70.0)),
        PathSegment::Close,
        PathSegment::MoveTo(p(40.0, 30.0)),
        PathSegment::LineTo(p(80.0, 30.0)),
        PathSegment::LineTo(p(60.0, 60.0)),
        PathSegment::Close,
    ]
}

#[test]
fn the_rest_mesh_is_the_identity() {
    let r = rest();
    let m = rest_mesh(&r);
    for q in [
        DVec2::new(10.0, 20.0),
        DVec2::new(60.0, 45.0),
        DVec2::new(110.0, 70.0),
        DVec2::new(-30.0, 200.0),
    ] {
        assert!(map(&m, &r, q).distance(q) < 1e-9, "{q:?}");
    }
}

#[test]
fn a_bend_at_rest_changes_no_point_and_no_segment() {
    let r = rest();
    let path = outline();
    let bent = bend_path(&path, &rest_mesh(&r), &r, 0.01).expect("bends");
    assert_eq!(bent.len(), path.len(), "nothing is subdivided at rest");
    for (a, b) in bent.iter().zip(&path) {
        assert_eq!(std::mem::discriminant(a), std::mem::discriminant(b));
    }
    for (a, b) in bent.iter().zip(&path) {
        match (a, b) {
            (PathSegment::MoveTo(x), PathSegment::MoveTo(y))
            | (PathSegment::LineTo(x), PathSegment::LineTo(y)) => {
                assert!(x.as_vec().distance(y.as_vec()) < 1e-9)
            }
            (PathSegment::CubicTo(a1, b1, c1), PathSegment::CubicTo(a2, b2, c2)) => {
                assert!(a1.as_vec().distance(a2.as_vec()) < 1e-9);
                assert!(b1.as_vec().distance(b2.as_vec()) < 1e-9);
                assert!(c1.as_vec().distance(c2.as_vec()) < 1e-9);
            }
            (PathSegment::Close, PathSegment::Close) => {}
            _ => panic!("segments differ"),
        }
    }
}

#[test]
fn a_corner_takes_its_tangents_and_the_inside_follows_the_sides() {
    let r = rest();
    let rest_m = rest_mesh(&r);
    let d = DVec2::new(10.0, -5.0);
    let m = moved(&rest_m, 0, d);
    for i in [0usize, 1, 4] {
        assert_eq!(m[i], rest_m[i] + d, "{i}");
    }
    assert_eq!(m[2], rest_m[2]);
    assert_eq!(m[3], rest_m[3]);
    let t = moved(&rest_m, 2, d);
    assert_eq!(t[2], rest_m[2] + d);
    assert_eq!(t[1], rest_m[1]);
    assert_ne!(t[6], rest_m[6], "the inner points follow the side");
    let still = moved(&rest_m, 7, DVec2::ZERO);
    assert!(
        still
            .iter()
            .zip(&rest_m)
            .all(|(a, b)| a.distance(*b) < 1e-9)
    );
}

#[test]
fn an_affine_mesh_keeps_lines_straight_and_moves_by_the_map() {
    let r = rest();
    let xf = DAffine2::from_translation(DVec2::new(5.0, -3.0))
        * DAffine2::from_angle(0.4)
        * DAffine2::from_scale(DVec2::new(1.5, 0.75));
    let want = rest_mesh(&r);
    let moved_mesh: Mesh = want.map(|q| xf.transform_point2(q));
    let square = vec![
        PathSegment::MoveTo(p(20.0, 30.0)),
        PathSegment::LineTo(p(60.0, 30.0)),
        PathSegment::LineTo(p(60.0, 50.0)),
        PathSegment::LineTo(p(20.0, 50.0)),
        PathSegment::Close,
    ];
    let bent = bend_path(&square, &moved_mesh, &r, 0.01).expect("bends");
    assert!(
        bent.iter().all(|s| !matches!(s, PathSegment::CubicTo(..))),
        "an affine patch keeps lines straight"
    );
    let corner = |s: &PathSegment| match s {
        PathSegment::MoveTo(q) | PathSegment::LineTo(q) => Some(q.as_vec()),
        _ => None,
    };
    let got: Vec<DVec2> = bent.iter().filter_map(corner).collect();
    let expect: Vec<DVec2> = [(20.0, 30.0), (60.0, 30.0), (60.0, 50.0), (20.0, 50.0)]
        .iter()
        .map(|&(x, y)| xf.transform_point2(DVec2::new(x, y)))
        .collect();
    for (g, e) in got.iter().zip(&expect) {
        assert!(g.distance(*e) < 1e-6, "{g:?} vs {e:?}");
    }
}

#[test]
fn a_curve_bent_by_a_curved_patch_stays_within_the_tolerance() {
    let r = rest();
    let mut m = rest_mesh(&r);
    // Bulge the top middle so the patch is not affine.
    m[1] += DVec2::new(0.0, -15.0);
    m[2] += DVec2::new(0.0, -15.0);
    coons_interior(&mut m);
    let curve = vec![
        PathSegment::MoveTo(p(10.0, 70.0)),
        PathSegment::CubicTo(p(30.0, 0.0), p(90.0, 0.0), p(110.0, 70.0)),
    ];
    let tol = 0.01;
    let bent = bend_path(&curve, &m, &r, tol).expect("bends");
    // Sample the bent curve's pieces and compare each to the true image of the source curve.
    let c = [
        DVec2::new(10.0, 70.0),
        DVec2::new(30.0, 0.0),
        DVec2::new(90.0, 0.0),
        DVec2::new(110.0, 70.0),
    ];
    let source = |t: f64| {
        let u = 1.0 - t;
        c[0] * (u * u * u)
            + c[1] * (3.0 * u * u * t)
            + c[2] * (3.0 * u * t * t)
            + c[3] * (t * t * t)
    };
    let mut bent_points: Vec<DVec2> = Vec::new();
    let mut cur = DVec2::ZERO;
    for s in &bent {
        match *s {
            PathSegment::MoveTo(q) | PathSegment::LineTo(q) => {
                cur = q.as_vec();
                bent_points.push(cur);
            }
            PathSegment::CubicTo(a, b, q) => {
                let k = [cur, a.as_vec(), b.as_vec(), q.as_vec()];
                for i in 1..=8 {
                    let t = f64::from(i) / 8.0;
                    let u = 1.0 - t;
                    bent_points.push(
                        k[0] * (u * u * u)
                            + k[1] * (3.0 * u * u * t)
                            + k[2] * (3.0 * u * t * t)
                            + k[3] * (t * t * t),
                    );
                }
                cur = q.as_vec();
            }
            _ => {}
        }
    }
    // Every bent point lies near the image of the source curve, within a few tolerances.
    for q in &bent_points {
        let best = (0..=20_000)
            .map(|i| map(&m, &r, source(f64::from(i) / 20_000.0)).distance(*q))
            .fold(f64::INFINITY, f64::min);
        assert!(
            best < 0.05,
            "bent point {q:?} is {best} from the true curve"
        );
    }
}

#[test]
fn an_invalid_mesh_or_rest_declines() {
    let r = rest();
    let path = outline();
    let mut bad = rest_mesh(&r);
    bad[5] = DVec2::new(f64::NAN, 0.0);
    assert!(bend_path(&path, &bad, &r, 0.01).is_none());
    let flat = Bounds::new(DVec2::new(0.0, 0.0), DVec2::new(0.0, 10.0));
    assert!(bend_path(&path, &rest_mesh(&flat), &flat, 0.01).is_none());
}

#[test]
fn a_quad_mesh_is_the_bilinear_surface_through_its_corners() {
    let r = rest();
    let corners = [
        DVec2::new(0.0, 0.0),
        DVec2::new(120.0, 10.0),
        DVec2::new(100.0, 90.0),
        DVec2::new(5.0, 60.0),
    ];
    let m = quad_mesh(&corners);
    let frame = frame_of(&r);
    for (i, c) in corners.iter().enumerate() {
        assert!(map(&m, &r, frame[i]).distance(*c) < 1e-9, "corner {i}");
    }
    let centre = (r.min + r.max) * 0.5;
    let mean = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
    assert!(map(&m, &r, centre).distance(mean) < 1e-6);
    assert_eq!(super::corners(&m), corners);
}

#[test]
fn a_parallelogram_is_one_affine_map_and_any_other_quad_is_not() {
    let r = rest();
    let para = [
        DVec2::new(0.0, 0.0),
        DVec2::new(100.0, 0.0),
        DVec2::new(120.0, 50.0),
        DVec2::new(20.0, 50.0),
    ];
    let a = quad_affine(&r, &para, 1e-6).expect("a parallelogram");
    for (i, c) in frame_of(&r).iter().enumerate() {
        assert!(
            a.transform_point2(*c).distance(para[i]) < 1e-9,
            "corner {i}"
        );
    }
    let quad = [
        DVec2::new(0.0, 0.0),
        DVec2::new(100.0, 0.0),
        DVec2::new(120.0, 50.0),
        DVec2::new(10.0, 50.0),
    ];
    assert!(quad_affine(&r, &quad, 1e-6).is_none());
}

#[test]
fn a_distortion_moves_one_corner_or_tapers_it_or_moves_a_side() {
    let f = [
        DVec2::new(0.0, 0.0),
        DVec2::new(90.0, 0.0),
        DVec2::new(90.0, 60.0),
        DVec2::new(0.0, 60.0),
    ];
    let d = DVec2::new(10.0, -4.0);
    let alone = distort_moved(&f, 0, d, false);
    assert_eq!(alone[0], f[0] + d);
    assert_eq!(&alone[1..], &f[1..]);
    // A level drag of the top-left corner: the top-right goes the other way, level too.
    let taper = distort_moved(&f, 0, d, true);
    assert_eq!(
        (taper[0], taper[1]),
        (DVec2::new(10.0, 0.0), DVec2::new(80.0, 0.0))
    );
    assert_eq!(&taper[2..], &f[2..]);
    // An upright drag of the bottom-right corner pairs it with the top-right.
    let up = distort_moved(&f, 2, DVec2::new(1.0, 12.0), true);
    assert_eq!(
        (up[2], up[1]),
        (DVec2::new(90.0, 72.0), DVec2::new(90.0, -12.0))
    );
    // The right side's handle moves its two corners and leaves the others.
    let side = distort_moved(&f, 5, d, false);
    assert_eq!((side[1], side[2]), (f[1] + d, f[2] + d));
    assert_eq!((side[0], side[3]), (f[0], f[3]));
    assert_eq!(distort_moved(&f, 9, d, true), f);
    assert_eq!(distort_handle(&f, 5), DVec2::new(90.0, 30.0));
}

#[test]
fn outline_bounds_are_the_tight_bounds_of_the_curves() {
    let path = vec![
        PathSegment::MoveTo(p(0.0, 0.0)),
        PathSegment::CubicTo(p(0.0, 100.0), p(100.0, 100.0), p(100.0, 0.0)),
        PathSegment::Close,
    ];
    let b = outline_bounds(&path).expect("has points");
    assert!((b.min - DVec2::new(0.0, 0.0)).length() < 1e-9);
    // A cubic's top is 75 (three quarters of its control height), not its control point's 100.
    assert!((b.max.y - 75.0).abs() < 1e-6, "{}", b.max.y);
    assert!(outline_bounds(&[]).is_none());
}

#[test]
fn padding_gives_a_flat_rectangle_a_unit_each_way() {
    let flat = Bounds::new(DVec2::new(5.0, 5.0), DVec2::new(9.0, 5.0)).padded();
    assert!((flat.height() - 1.0).abs() < 1e-9);
    assert!((flat.width() - 4.0).abs() < 1e-9);
}
