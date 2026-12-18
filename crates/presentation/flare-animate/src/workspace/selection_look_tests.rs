use super::*;

#[test]
fn the_grid_keeps_its_step_and_thins_out_past_the_bound() {
    assert_eq!(grid(100.0, 40.0, 4.0), (25, 10));
    // Never nothing, whatever the area or the step.
    assert_eq!(grid(0.0, 0.0, 4.0), (1, 1));
    assert_eq!(grid(10.0, 10.0, f64::NAN), (10, 10));
    // A huge drawing up close: sparser dots, never more than the bound.
    let (columns, rows) = grid(100_000.0, 50_000.0, 1.0);
    assert!(f64::from(columns) * f64::from(rows) <= MAX_CELLS);
    assert!(columns > rows, "the shape of the area is kept");
}
