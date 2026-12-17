#![allow(clippy::expect_used)]

use emath::{Pos2, Rect};
use glamx::{DAffine2, DVec2};

use super::handles::Handle;
use super::{Frame, Grab, grab_at};

fn local() -> Rect {
    Rect::from_min_max(Pos2::new(-50.0, -20.0), Pos2::new(50.0, 20.0))
}

/// The box turned a quarter clockwise on screen and put at (200, 100).
fn turned() -> Frame {
    let m = DAffine2::from_translation(DVec2::new(200.0, 100.0))
        * DAffine2::from_angle(std::f64::consts::FRAC_PI_2);
    Frame::new(local(), m).expect("a solid frame")
}

fn near(a: Pos2, b: Pos2) -> bool {
    (a - b).length() < 1e-3
}

#[test]
fn an_upright_frame_grabs_as_the_plain_box_does() {
    let b = Rect::from_min_max(Pos2::new(10.0, 20.0), Pos2::new(110.0, 70.0));
    let frame = Frame::upright(b);
    for p in [
        Pos2::new(111.0, 69.0),
        Pos2::new(60.0, 21.0),
        Pos2::new(60.0, 45.0),
        Pos2::new(120.0, 80.0),
        Pos2::new(300.0, 300.0),
    ] {
        assert_eq!(
            frame.grab_at(p, 6.0, false),
            grab_at(b, p, 6.0, false),
            "{p:?}"
        );
    }
    assert_eq!(frame.bounds(), b);
}

#[test]
fn a_turned_frame_has_its_handles_on_the_turned_sides() {
    let frame = turned();
    // The right edge of the box (x = 50) turned a quarter clockwise points down.
    assert!(near(frame.handle(Handle::Right), Pos2::new(200.0, 150.0)));
    assert!(near(frame.handle(Handle::Top), Pos2::new(220.0, 100.0)));
    assert_eq!(
        frame.grab_at(Pos2::new(200.0, 151.0), 4.0, false),
        Some(Grab::Scale(Handle::Right))
    );
    assert_eq!(
        frame.grab_at(Pos2::new(200.0, 100.0), 4.0, false),
        Some(Grab::Move)
    );
    // Off the frame.
    assert!(!frame.contains(Pos2::new(240.0, 60.0)));
    let knob = frame
        .rotate_knob(Handle::BottomRight, 4.0)
        .expect("a corner has a knob");
    assert_eq!(frame.grab_at(knob, 4.0, false), Some(Grab::Rotate));
}

#[test]
fn a_handle_of_a_turned_frame_scales_along_the_symbols_own_side() {
    let frame = turned();
    // Pulling the right handle (now at the bottom) 50 further down makes it half as wide again.
    let m = frame
        .scale_matrix(Handle::Right, Pos2::new(200.0, 200.0), false)
        .expect("a scale");
    let left = frame.handle(Handle::Left);
    let moved_left = m.transform_point2(DVec2::new(f64::from(left.x), f64::from(left.y)));
    assert!(
        (moved_left - DVec2::new(200.0, 50.0)).length() < 1e-6,
        "the far side stays"
    );
    let right = m.transform_point2(DVec2::new(200.0, 150.0));
    assert!(
        (right - DVec2::new(200.0, 200.0)).length() < 1e-6,
        "{right:?}"
    );
    // Its height (now across the stage) is left alone.
    let top = m.transform_point2(DVec2::new(220.0, 100.0));
    assert!((top - DVec2::new(220.0, 125.0)).length() < 1e-6, "{top:?}");
    // Sideways drift of the pointer does not skew it.
    let drift = frame
        .scale_matrix(Handle::Right, Pos2::new(260.0, 200.0), false)
        .expect("a scale");
    assert!(
        (drift.transform_point2(DVec2::new(200.0, 150.0)) - DVec2::new(200.0, 200.0)).length()
            < 1e-6
    );
    assert!(
        frame
            .scale_matrix(Handle::Right, Pos2::new(200.0, 150.0), false)
            .is_none(),
        "on the handle itself nothing changes"
    );
}

#[test]
fn a_frame_follows_what_was_done_to_it_and_refuses_a_flat_matrix() {
    let frame = turned();
    let m = frame
        .scale_matrix(Handle::Right, Pos2::new(200.0, 200.0), false)
        .expect("a scale");
    let after = frame.moved_by(m);
    assert!(near(after.handle(Handle::Right), Pos2::new(200.0, 200.0)));
    let flat = DAffine2::from_scale(DVec2::new(1.0, 0.0));
    assert!(Frame::new(local(), flat).is_none());
}

#[test]
fn a_turned_edge_skews_along_itself() {
    let frame = turned();
    // The top edge (x = 220 on the stage after the turn) slides along itself: up and down.
    let m = frame
        .skew_matrix(Handle::Top, Pos2::new(220.0, 130.0))
        .expect("a skew");
    let top = m.transform_point2(DVec2::new(220.0, 100.0));
    assert!((top - DVec2::new(220.0, 130.0)).length() < 1e-6, "{top:?}");
    let bottom = m.transform_point2(DVec2::new(180.0, 100.0));
    assert!(
        (bottom - DVec2::new(180.0, 100.0)).length() < 1e-6,
        "{bottom:?}"
    );
    assert!(frame.skew_matrix(Handle::TopLeft, Pos2::ZERO).is_none());
}
