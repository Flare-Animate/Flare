use egui::epaint::{CircleShape, RectShape};
use egui::{Color32, CornerRadius, Rect, Stroke, StrokeKind};

use super::*;

const MIRROR: Linear = Linear {
    x: Vec2::new(-1.0, 0.0),
    y: Vec2::Y,
};

#[test]
fn a_mirror_flips_points_about_the_pivot() {
    let mut line = Shape::line_segment([Pos2::new(10.0, 0.0), Pos2::new(20.0, 5.0)], Stroke::NONE);
    warp_shape(&mut line, Pos2::ZERO, MIRROR);
    let Shape::LineSegment { points, .. } = line else {
        panic!("still a line");
    };
    assert_eq!(points, [Pos2::new(-10.0, 0.0), Pos2::new(-20.0, 5.0)]);
}

#[test]
fn a_rectangle_becomes_the_shape_it_maps_to() {
    let slant = Linear {
        x: Vec2::X,
        y: Vec2::new(1.0, 1.0),
    };
    let mut rect = Shape::Rect(RectShape::new(
        Rect::from_min_max(Pos2::ZERO, Pos2::new(10.0, 10.0)),
        CornerRadius::ZERO,
        Color32::RED,
        Stroke::NONE,
        StrokeKind::Inside,
    ));
    warp_shape(&mut rect, Pos2::ZERO, slant);
    let Shape::Path(path) = rect else {
        panic!("a four-sided path");
    };
    assert!(
        path.points.contains(&Pos2::new(20.0, 10.0)),
        "{:?}",
        path.points
    );
}

#[test]
fn a_circle_only_moves() {
    let stretch = Linear {
        x: Vec2::new(3.0, 0.0),
        y: Vec2::Y,
    };
    let mut dot = Shape::Circle(CircleShape::filled(Pos2::new(2.0, 1.0), 4.0, Color32::RED));
    warp_shape(&mut dot, Pos2::ZERO, stretch);
    let Shape::Circle(c) = dot else {
        panic!("still a circle");
    };
    assert_eq!((c.center, c.radius), (Pos2::new(6.0, 1.0), 4.0));
}

#[test]
fn the_identity_is_known() {
    assert!(Linear::IDENTITY.is_identity());
    assert!(!MIRROR.is_identity());
}
