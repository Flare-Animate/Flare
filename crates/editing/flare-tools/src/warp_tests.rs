#![allow(clippy::expect_used)]

use crate::warp::{MAX_PINS, MAX_POINTS, Pin, WarpError, warp_point, warp_points};
use glamx::DVec2;

fn pin(rest: (f64, f64), at: (f64, f64)) -> Pin {
    Pin {
        rest: DVec2::new(rest.0, rest.1),
        at: DVec2::new(at.0, at.1),
    }
}

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn no_pins_and_pins_at_identity_move_nothing() {
    let points = [DVec2::new(3.0, 4.0), DVec2::new(-10.0, 7.5)];
    assert_eq!(warp_points(&[], &points).expect("warp"), points.to_vec());
    let still = [
        pin((0.0, 0.0), (0.0, 0.0)),
        pin((50.0, 0.0), (50.0, 0.0)),
        pin((0.0, 50.0), (0.0, 50.0)),
    ];
    for v in [
        DVec2::new(10.0, 10.0),
        DVec2::new(40.0, 5.0),
        DVec2::new(200.0, -30.0),
    ] {
        assert!(
            close(warp_point(&still, v), v),
            "identity pins leave {v:?} alone"
        );
    }
}

#[test]
fn a_pin_lands_exactly_where_it_is_dragged() {
    let pins = [pin((0.0, 0.0), (5.0, 2.0)), pin((100.0, 0.0), (100.0, 0.0))];
    assert!(close(
        warp_point(&pins, DVec2::new(0.0, 0.0)),
        DVec2::new(5.0, 2.0)
    ));
}

#[test]
fn a_dragged_pin_moves_its_neighbourhood_more_than_what_is_far_from_it() {
    let pins = [
        pin((0.0, 0.0), (0.0, 30.0)),
        pin((200.0, 0.0), (200.0, 0.0)),
        pin((0.0, 200.0), (0.0, 200.0)),
    ];
    let near = DVec2::new(5.0, 5.0);
    let far = DVec2::new(190.0, 190.0);
    let near_move = (warp_point(&pins, near) - near).length();
    let far_move = (warp_point(&pins, far) - far).length();
    assert!(
        near_move > 10.0,
        "the neighbourhood follows: moved {near_move}"
    );
    assert!(
        far_move < near_move / 3.0,
        "the far point stays: moved {far_move}"
    );
}

#[test]
fn rotating_every_pin_rotates_the_shape_without_stretching_it() {
    // Every pin turns a quarter about the origin: rigid, so a point turns the same way.
    let pins = [
        pin((10.0, 0.0), (0.0, 10.0)),
        pin((-10.0, 0.0), (0.0, -10.0)),
        pin((0.0, 10.0), (-10.0, 0.0)),
    ];
    let (a, b) = (DVec2::new(4.0, 2.0), DVec2::new(-3.0, 6.0));
    let (wa, wb) = (warp_point(&pins, a), warp_point(&pins, b));
    assert!(
        close(wa, DVec2::new(-2.0, 4.0)),
        "a turns a quarter: {wa:?}"
    );
    assert!(
        close(wb, DVec2::new(-6.0, -3.0)),
        "b turns a quarter: {wb:?}"
    );
    assert!(
        ((wa - wb).length() - (a - b).length()).abs() < 1e-9,
        "distances are kept"
    );
}

#[test]
fn a_degenerate_set_of_pins_stays_finite() {
    let same = [pin((5.0, 5.0), (9.0, 9.0)), pin((5.0, 5.0), (1.0, 1.0))];
    assert!(warp_point(&same, DVec2::new(20.0, 3.0)).is_finite());
    let one = [pin((5.0, 5.0), (9.0, 9.0))];
    assert!(close(
        warp_point(&one, DVec2::new(5.0, 5.0)),
        DVec2::new(9.0, 9.0)
    ));
    assert!(
        close(
            warp_point(&one, DVec2::new(7.0, 5.0)),
            DVec2::new(11.0, 9.0)
        ),
        "one pin translates"
    );
}

#[test]
fn bounds_and_bad_numbers_are_refused() {
    let many = vec![pin((0.0, 0.0), (1.0, 1.0)); MAX_PINS + 1];
    assert_eq!(
        warp_points(&many, &[DVec2::ZERO]),
        Err(WarpError::TooManyPins(MAX_PINS + 1))
    );
    let points = vec![DVec2::ZERO; MAX_POINTS + 1];
    assert_eq!(
        warp_points(&[], &points),
        Err(WarpError::TooManyPoints(MAX_POINTS + 1))
    );
    let bad = [pin((f64::NAN, 0.0), (1.0, 1.0))];
    assert_eq!(warp_points(&bad, &[DVec2::ZERO]), Err(WarpError::NotFinite));
    assert_eq!(
        warp_points(&[], &[DVec2::new(f64::INFINITY, 0.0)]),
        Err(WarpError::NotFinite)
    );
    assert!(warp_points(&vec![pin((0.0, 0.0), (1.0, 1.0)); MAX_PINS], &[DVec2::ZERO]).is_ok());
}
