#![allow(clippy::expect_used)]

use super::*;
use flare_input::PointerKind;

fn pen(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 0.7, PointerKind::Pen).expect("sample")
}

fn ruler(kind: GuideKind) -> Guide {
    Guide {
        kind,
        ..Guide::placed_on(DVec2::new(1000.0, 600.0))
    }
}

fn near(s: InputSample, x: f64, y: f64) -> bool {
    (s.x - x).abs() < 1e-6 && (s.y - y).abs() < 1e-6
}

#[test]
fn the_rulers_are_named_for_the_command_line_and_found_by_name() {
    for kind in GuideKind::ALL {
        assert_eq!(GuideKind::from_key(kind.key()), Some(kind));
    }
    assert_eq!(GuideKind::from_key("grid"), None);
}

#[test]
fn no_ruler_leaves_a_stroke_alone() {
    let stroke = [pen(0.0, 0.0), pen(13.0, 7.0), pen(-4.0, 22.0)];
    assert_eq!(guide_all(&stroke, ruler(GuideKind::Off)), stroke);
    let mut guided = Guided::new(ruler(GuideKind::Off), 1.0);
    for s in stroke {
        assert_eq!(guided.push(s), Some(s));
    }
}

#[test]
fn parallel_lines_keep_a_wobbly_stroke_on_the_line_at_their_angle() {
    let mut guide = ruler(GuideKind::Parallel);
    guide.angle = 45.0;
    let stroke = [
        pen(10.0, 10.0),
        pen(12.0, 9.0),
        pen(30.0, -8.0),
        pen(52.0, -35.0),
    ];
    let laid = guide_all(&stroke, guide);
    // The first move inside the lock distance is held back until the line is chosen.
    assert_eq!(laid.len(), 3);
    assert_eq!(laid[0], stroke[0]);
    for s in &laid {
        // Up and to the right at 45°: x - 10 = -(y - 10).
        assert!(((s.x - 10.0) + (s.y - 10.0)).abs() < 1e-9, "{s:?}");
        assert_eq!(s.pressure, 0.7);
    }
}

#[test]
fn a_perspective_stroke_heads_for_the_vanishing_point_it_first_moves_towards() {
    let mut guide = ruler(GuideKind::Perspective);
    guide.points = [
        DVec2::new(-500.0, 300.0),
        DVec2::new(1500.0, 300.0),
        DVec2::new(500.0, 5000.0),
    ];
    guide.vanishing = 3;
    let start = (500.0, 100.0);
    let rightwards = guide_all(
        &[pen(start.0, start.1), pen(540.0, 100.0), pen(700.0, 160.0)],
        guide,
    );
    let to_right = DVec2::new(1500.0 - 500.0, 300.0 - 100.0).normalize();
    for s in &rightwards[1..] {
        let off = DVec2::new(s.x - 500.0, s.y - 100.0);
        assert!(off.perp_dot(to_right).abs() < 1e-6, "{s:?}");
    }
    let downwards = guide_all(
        &[pen(start.0, start.1), pen(501.0, 130.0), pen(520.0, 400.0)],
        guide,
    );
    let last = downwards.last().copied().expect("drawn");
    let to_below = DVec2::new(0.0, 4900.0).normalize();
    assert!(
        DVec2::new(last.x - 500.0, last.y - 100.0)
            .perp_dot(to_below)
            .abs()
            < 1e-6
    );
    // With one point only, every stroke heads for it, whichever way it starts.
    guide.vanishing = 1;
    let one = guide_all(
        &[pen(500.0, 100.0), pen(500.0, 140.0), pen(480.0, 200.0)],
        guide,
    );
    let to_left = DVec2::new(-1000.0, 200.0).normalize();
    for s in &one {
        assert!(DVec2::new(s.x - 500.0, s.y - 100.0).perp_dot(to_left).abs() < 1e-6);
    }
}

#[test]
fn an_ellipse_keeps_the_stroke_on_the_one_through_where_it_started() {
    let mut guide = ruler(GuideKind::Ellipse);
    guide.points[0] = DVec2::new(0.0, 0.0);
    guide.ratio = 0.5;
    // Starting at (100, 0) is on the ellipse with half-axes 100 across and 50 down.
    let laid = guide_all(
        &[
            pen(100.0, 0.0),
            pen(90.0, 40.0),
            pen(0.0, 70.0),
            pen(-130.0, 3.0),
        ],
        guide,
    );
    assert_eq!(laid.len(), 4);
    for s in &laid {
        let on = (s.x / 100.0).powi(2) + (s.y / 50.0).powi(2);
        assert!((on - 1.0).abs() < 1e-9, "{s:?} is {on}");
    }
    assert!(near(laid[2], 0.0, 50.0));
    // Turned a quarter, the long axis stands up.
    guide.angle = 90.0;
    let turned = guide_all(&[pen(0.0, -100.0), pen(80.0, 0.0)], guide);
    assert!(near(turned[1], 50.0, 0.0), "{:?}", turned[1]);
}

#[test]
fn a_ratio_out_of_range_is_held_to_a_circle_or_the_flattest_ellipse() {
    let mut guide = ruler(GuideKind::Ellipse);
    guide.points[0] = DVec2::ZERO;
    guide.ratio = f64::NAN;
    let laid = guide_all(&[pen(10.0, 0.0), pen(0.0, 3.0)], guide);
    assert!(near(laid[1], 0.0, 10.0));
    guide.ratio = 0.0;
    let flat = guide_all(&[pen(10.0, 0.0), pen(0.0, 3.0)], guide);
    assert!(near(flat[1], 0.0, 10.0 * MIN_RATIO));
}

#[test]
fn the_lock_distance_is_on_screen_so_it_shrinks_on_the_stage_as_the_stage_is_zoomed_in() {
    let guide = ruler(GuideKind::Parallel);
    let mut close = Guided::new(guide, 4.0);
    close.push(pen(0.0, 0.0));
    assert!(close.push(pen(2.0, 0.0)).is_some());
    let mut far = Guided::new(guide, 0.5);
    far.push(pen(0.0, 0.0));
    assert!(far.push(pen(10.0, 0.0)).is_none());
}

#[test]
fn handles_are_the_points_in_use_and_move_only_to_finite_places() {
    let mut guide = ruler(GuideKind::Perspective);
    guide.vanishing = 2;
    assert_eq!(guide.handles().len(), 2);
    let at = guide.points[1];
    assert_eq!(guide.handle_near(at + DVec2::new(3.0, 0.0), 5.0), Some(1));
    assert_eq!(guide.handle_near(at + DVec2::new(30.0, 0.0), 5.0), None);
    guide.move_handle(1, DVec2::new(7.0, 8.0));
    assert_eq!(guide.points[1], DVec2::new(7.0, 8.0));
    guide.move_handle(1, DVec2::new(f64::NAN, 0.0));
    guide.move_handle(2, DVec2::new(1.0, 1.0));
    assert_eq!(guide.points[1], DVec2::new(7.0, 8.0));
    assert_ne!(guide.points[2], DVec2::new(1.0, 1.0));
    guide.kind = GuideKind::Ellipse;
    assert_eq!(guide.handles().len(), 1);
    guide.kind = GuideKind::Parallel;
    assert!(guide.handles().is_empty());
}

#[test]
fn the_preview_shows_the_track_through_the_pointer() {
    let mut guide = ruler(GuideKind::Perspective);
    guide.vanishing = 3;
    assert_eq!(guide.preview(DVec2::new(10.0, 10.0)).len(), 3);
    guide.kind = GuideKind::Ellipse;
    let ellipse = guide.preview(guide.points[0] + DVec2::new(40.0, 0.0));
    assert_eq!(ellipse.len(), 1);
    assert!(ellipse[0].len() > 32);
    assert!(guide.preview(guide.points[0]).is_empty());
    guide.kind = GuideKind::Off;
    assert!(guide.preview(DVec2::ZERO).is_empty());
}
