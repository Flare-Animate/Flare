#![allow(clippy::expect_used)]

use flare_core::{DocumentPoint, Rgba8, ShapeId};
use glamx::{DAffine2, DVec2};

use super::*;
use crate::shape::{PathSegment, Shape, Stroke};

fn grid() -> Grid {
    Grid::new(DVec2::new(0.0, 0.0), DVec2::new(100.0, 50.0), 3, 3).expect("grid")
}

fn close(a: DVec2, b: DVec2) -> bool {
    a.distance(b) < 1e-6
}

#[test]
fn a_grid_at_rest_moves_nothing_inside_or_outside() {
    let rest = Deformer::Grid(grid());
    assert!(rest.is_rest());
    for p in [
        DVec2::new(0.0, 0.0),
        DVec2::new(37.0, 11.0),
        DVec2::new(100.0, 50.0),
        DVec2::new(-20.0, 70.0),
    ] {
        assert!(close(rest.map(p), p), "{p:?} went to {:?}", rest.map(p));
    }
}

#[test]
fn a_dragged_grid_point_takes_the_artwork_under_it_exactly_there_and_the_rest_follows() {
    let g = Deformer::Grid(grid());
    // The middle point, at (50, 25), pulled up 20: a bulge.
    let bulged = g.moved(4, DVec2::new(50.0, 5.0)).expect("moved");
    assert!(close(
        bulged.map(DVec2::new(50.0, 25.0)),
        DVec2::new(50.0, 5.0)
    ));
    // The corners stay; a point between moves part of the way, smoothly.
    assert!(close(bulged.map(DVec2::ZERO), DVec2::ZERO));
    let between = bulged.map(DVec2::new(50.0, 12.5));
    assert!(between.y < 12.5 && between.y > -5.0, "{between:?}");
    let near = bulged.map(DVec2::new(51.0, 25.0));
    assert!(
        near.distance(DVec2::new(51.0, 5.0)) < 1.0,
        "smooth: {near:?}"
    );
}

#[test]
fn squash_and_stretch_scale_the_artwork_with_the_grid() {
    let g = grid();
    // Every point pushed down to half height: squashed.
    let squashed: Vec<DVec2> = g
        .points()
        .iter()
        .map(|p| DVec2::new(p.x, p.y * 0.5))
        .collect();
    let d = Deformer::Grid(g).with_points(squashed).expect("posed");
    assert!(close(d.map(DVec2::new(30.0, 40.0)), DVec2::new(30.0, 20.0)));
}

#[test]
fn grids_are_bounded_and_checked() {
    let (min, size) = (DVec2::ZERO, DVec2::splat(10.0));
    assert_eq!(Grid::new(min, size, 1, 3), Err(DeformerError::GridSize));
    assert_eq!(
        Grid::new(min, size, 3, MAX_GRID + 1),
        Err(DeformerError::GridSize)
    );
    assert_eq!(
        Grid::new(min, DVec2::new(0.0, 5.0), 2, 2),
        Err(DeformerError::EmptyArea)
    );
    assert_eq!(
        Grid::new(DVec2::splat(f64::NAN), size, 2, 2),
        Err(DeformerError::OutOfRange)
    );
    let g = Deformer::Grid(Grid::new(min, size, 2, 2).expect("grid"));
    assert_eq!(
        g.with_points(vec![DVec2::ZERO; 3]),
        Err(DeformerError::PointCount {
            expected: 4,
            got: 3
        })
    );
    assert_eq!(g.moved(4, DVec2::ZERO), Err(DeformerError::NoSuchPoint(4)));
    assert_eq!(
        g.moved(0, DVec2::splat(MAX_COORDINATE * 2.0)),
        Err(DeformerError::OutOfRange)
    );
}

fn hose() -> Bend {
    Bend::straight(DVec2::new(0.0, 0.0), DVec2::new(100.0, 0.0), 3).expect("bend")
}

#[test]
fn a_bend_line_at_rest_moves_nothing() {
    let rest = Deformer::Bend(hose());
    for p in [
        DVec2::new(10.0, 5.0),
        DVec2::new(80.0, -7.0),
        DVec2::new(120.0, 3.0),
        DVec2::new(-10.0, 2.0),
    ] {
        assert!(close(rest.map(p), p), "{p:?} went to {:?}", rest.map(p));
    }
}

#[test]
fn a_hose_arm_bent_at_its_elbow_keeps_its_thickness_and_its_hand_follows() {
    // Elbow at (50, 0) stays; the hand at (100, 0) swings down to (50, 50): a right angle.
    let bent = Deformer::Bend(hose())
        .moved(2, DVec2::new(50.0, 50.0))
        .expect("bent");
    assert!(close(
        bent.map(DVec2::new(100.0, 0.0)),
        DVec2::new(50.0, 50.0)
    ));
    assert!(close(bent.map(DVec2::new(0.0, 0.0)), DVec2::ZERO));
    // A point 4 above the line near the hand ends up 4 to the same side of the bent line:
    // the line now runs down, so "above" (its left) is to the right, +x.
    let edge = bent.map(DVec2::new(100.0, -4.0));
    assert!(
        edge.distance(DVec2::new(50.0, 50.0)) > 3.5 && edge.distance(DVec2::new(50.0, 50.0)) < 4.5
    );
    assert!(edge.x > 50.0, "{edge:?}");
}

#[test]
fn a_hose_stretched_long_carries_its_hand_along() {
    let stretched = Deformer::Bend(hose())
        .with_points(vec![
            DVec2::ZERO,
            DVec2::new(100.0, 0.0),
            DVec2::new(200.0, 0.0),
        ])
        .expect("posed");
    assert!(close(
        stretched.map(DVec2::new(75.0, 2.0)),
        DVec2::new(150.0, 2.0)
    ));
}

#[test]
fn bend_lines_are_bounded_and_checked() {
    assert_eq!(Bend::new(vec![DVec2::ZERO]), Err(DeformerError::BendSize));
    assert_eq!(
        Bend::new(vec![DVec2::ZERO, DVec2::ZERO]),
        Err(DeformerError::RepeatedPoint)
    );
    assert_eq!(
        Bend::straight(DVec2::ZERO, DVec2::X, MAX_BEND_POINTS + 1),
        Err(DeformerError::BendSize)
    );
}

#[test]
fn deformers_tween_point_by_point_only_with_one_like_them() {
    let rest = Deformer::Grid(grid());
    let pulled = rest.moved(4, DVec2::new(50.0, 5.0)).expect("moved");
    let half = rest.between(&pulled, 0.5);
    assert!(close(half.points()[4], DVec2::new(50.0, 15.0)));
    let other = Deformer::Bend(hose());
    assert!(!rest.tweens_with(&other));
    assert_eq!(rest.between(&other, 0.5), rest, "holds");
    assert_ne!(rest.fingerprint(), pulled.fingerprint());
    assert_eq!(pulled.rest(), rest);
}

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

#[test]
fn a_bent_shape_is_still_curves_close_to_the_true_bend_and_keeps_its_look() {
    let shape = Shape::new(
        ShapeId::new(),
        vec![
            PathSegment::MoveTo(point(0.0, 0.0)),
            PathSegment::LineTo(point(100.0, 0.0)),
            PathSegment::LineTo(point(100.0, 50.0)),
            PathSegment::LineTo(point(0.0, 50.0)),
            PathSegment::Close,
        ],
        Rgba8::opaque(200, 40, 40),
    )
    .expect("shape")
    .with_stroke(Stroke::new(2.0, Rgba8::opaque(0, 0, 0)).expect("stroke"));
    let bulged = Deformer::Grid(grid())
        .moved(1, DVec2::new(50.0, -20.0))
        .expect("moved");
    let mapper = bulged.mapper();
    // The shape is drawn at half size: its points are doubled into the grid's space.
    let to_space = DAffine2::from_scale(DVec2::splat(2.0));
    let small = Shape::new(
        shape.id(),
        shape
            .path()
            .iter()
            .map(|s| match *s {
                PathSegment::MoveTo(p) => {
                    PathSegment::MoveTo(point(p.as_vec().x / 2.0, p.as_vec().y / 2.0))
                }
                PathSegment::LineTo(p) => {
                    PathSegment::LineTo(point(p.as_vec().x / 2.0, p.as_vec().y / 2.0))
                }
                other => other,
            })
            .collect(),
        shape.fill(),
    )
    .expect("small")
    .painted_like(&shape);
    let bent = deform_shape(&small, to_space, &mapper).expect("bent");
    assert_eq!(bent.id(), shape.id(), "still the same shape, to pick it");
    assert_eq!(bent.fill(), shape.fill());
    // Drawn 2 wide in a shape shown at double size, the line shows 4 wide in the grid's space.
    assert!((bent.stroke().expect("stroke").width() - 4.0).abs() < 1e-9);
    // Every piece is a curve, and the top edge's middle went up with the grid point.
    assert!(
        bent.path()
            .iter()
            .skip(1)
            .all(|s| matches!(s, PathSegment::CubicTo(..) | PathSegment::Close))
    );
    let top: Vec<DVec2> = bent
        .path()
        .iter()
        .filter_map(|s| match s {
            PathSegment::CubicTo(_, _, p) => Some(p.as_vec()),
            _ => None,
        })
        .collect();
    let highest = top.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    assert!(highest < -15.0, "the top bulged up to near -20: {highest}");
    // Bent more finely where it bends: more than the four sides, but bounded.
    assert!(
        top.len() > 4 && top.len() <= 5 * MAX_PIECES,
        "{}",
        top.len()
    );
}

#[test]
fn a_bend_line_s_points_turn_as_their_kind_says_and_a_straight_one_is_unchanged() {
    let bend = Bend::straight(DVec2::new(0.0, 0.0), DVec2::new(100.0, 0.0), 5).expect("bend");
    // Auto points through a straight line keep it straight: the same as before vertices.
    let pieces = bend.pieces();
    assert_eq!(pieces.len(), 4);
    assert!(pieces.iter().flatten().all(|c| c.y.abs() < 1e-9));
    // A corner in the middle of a bent line: straight sides meeting there.
    let posed = bend
        .clone()
        .with_points(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(25.0, 10.0),
            DVec2::new(50.0, 30.0),
            DVec2::new(75.0, 10.0),
            DVec2::new(100.0, 0.0),
        ])
        .expect("posed");
    let mut vertices = posed.vertices();
    vertices[2] = BendVertex::new(VertexKind::Corner, DVec2::ZERO, DVec2::ZERO);
    let cornered = posed
        .clone()
        .with_vertices(vertices.clone())
        .expect("corner");
    assert_eq!(
        cornered.pieces()[1][2],
        DVec2::new(50.0, 30.0),
        "no handle into it"
    );
    assert_ne!(posed.pieces()[1][2], DVec2::new(50.0, 30.0));
    // A cusp's handles are its own, and a tween goes between them.
    vertices[2] = BendVertex::new(
        VertexKind::Cusp,
        DVec2::new(-5.0, 20.0),
        DVec2::new(5.0, 20.0),
    );
    let cusp = Deformer::Bend(posed.clone().with_vertices(vertices).expect("cusp"));
    let Deformer::Bend(shown) = &cusp else {
        unreachable!()
    };
    assert_eq!(shown.pieces()[2][1], DVec2::new(55.0, 50.0));
    let half = Deformer::Bend(posed).between(&cusp, 0.5);
    let Deformer::Bend(half) = half else {
        unreachable!()
    };
    // From the handle the smooth curve showed there, (75 - 25) / 6 along, to the cusp's.
    let v = half.vertices()[2];
    assert_eq!(v.kind, VertexKind::Cusp);
    assert!(
        v.handle_out
            .distance(DVec2::new((50.0 / 6.0 + 5.0) / 2.0, 10.0))
            < 1e-9,
        "{v:?}"
    );
    assert!(!half.is_rest());
}

#[test]
fn presets_pose_a_grid_and_a_bend_line_from_rest() {
    let grid = Grid::new(DVec2::new(0.0, 0.0), DVec2::new(100.0, 100.0), 4, 4).expect("grid");
    let squash = GridPreset::Squash.apply(&grid).expect("squash");
    // Squashed onto its base: the top comes down, the base stays.
    let top = squash.points()[1].y;
    let base = squash.points()[squash.points().len() - 2].y;
    assert!(top > 20.0, "{top}");
    assert!((base - 100.0).abs() < 1e-9);
    let stretch = GridPreset::Stretch.apply(&grid).expect("stretch");
    assert!(stretch.points()[1].y < -20.0);
    for preset in GridPreset::ALL {
        assert!(!preset.apply(&grid).expect("posed").is_rest(), "{preset:?}");
    }
    let bend = Bend::straight(DVec2::new(0.0, 0.0), DVec2::new(100.0, 0.0), 5).expect("bend");
    let c = BendPreset::C.apply(&bend).expect("c");
    let reversed = BendPreset::ReversedC.apply(&bend).expect("reversed");
    assert!(
        (c.points()[2].y + reversed.points()[2].y).abs() < 1e-9,
        "mirror images"
    );
    assert!(c.points()[2].y.abs() > 20.0);
    let z = BendPreset::Z.apply(&bend).expect("z");
    assert!(z.vertices().iter().all(|v| v.kind == VertexKind::Corner));
    assert!(
        BendPreset::Straight
            .apply(&bend)
            .expect("straight")
            .is_rest()
    );
    // A preset keeps the rest pose, so it tweens with the line it came from.
    assert!(Deformer::Bend(c).tweens_with(&Deformer::Bend(bend)));
}
