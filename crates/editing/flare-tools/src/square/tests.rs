use emath::Pos2;

use super::square;

const FROM: Pos2 = Pos2::new(100.0, 50.0);

#[test]
fn both_sides_take_the_longer_one() {
    assert_eq!(
        square(FROM, Pos2::new(180.0, 70.0)),
        Pos2::new(180.0, 130.0)
    );
    assert_eq!(
        square(FROM, Pos2::new(110.0, 120.0)),
        Pos2::new(170.0, 120.0)
    );
}

#[test]
fn the_square_grows_the_way_the_pointer_went() {
    for (to, end) in [
        (Pos2::new(20.0, 40.0), Pos2::new(20.0, -30.0)),
        (Pos2::new(130.0, -50.0), Pos2::new(200.0, -50.0)),
        (Pos2::new(60.0, 60.0), Pos2::new(60.0, 90.0)),
    ] {
        assert_eq!(square(FROM, to), end, "to {to:?}");
    }
}

#[test]
fn a_drag_straight_along_one_axis_still_makes_a_square() {
    assert_eq!(
        square(FROM, Pos2::new(160.0, 50.0)),
        Pos2::new(160.0, 110.0)
    );
    assert_eq!(square(FROM, Pos2::new(100.0, 10.0)), Pos2::new(140.0, 10.0));
}

#[test]
fn a_square_drag_is_left_alone_and_a_click_stays_a_click() {
    assert_eq!(square(FROM, Pos2::new(140.0, 90.0)), Pos2::new(140.0, 90.0));
    assert_eq!(square(FROM, FROM), FROM);
}

#[test]
fn a_point_that_is_not_finite_comes_back_unchanged() {
    let bad = Pos2::new(f32::NAN, 3.0);
    assert!(square(FROM, bad).x.is_nan());
    assert_eq!(
        square(Pos2::new(f32::INFINITY, 0.0), Pos2::new(5.0, 6.0)),
        Pos2::new(5.0, 6.0)
    );
}
