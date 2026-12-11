#![allow(clippy::expect_used)]

use super::*;

const RED: Color32 = Color32::from_rgb(255, 0, 0);
const BLUE: Color32 = Color32::from_rgb(0, 0, 255);
const GREEN: Color32 = Color32::from_rgb(0, 255, 0);

#[test]
fn the_ramp_is_the_ends_at_zero_and_one_and_mixed_between_them() {
    assert_eq!(sample(RED, &[], BLUE, 0.0), RED);
    assert_eq!(sample(RED, &[], BLUE, 1.0), BLUE);
    let middle = sample(RED, &[], BLUE, 0.5);
    assert_eq!((middle.r(), middle.b()), (128, 128));
    // An inner stop is where its colour shows exactly.
    assert_eq!(sample(RED, &[(0.25, GREEN)], BLUE, 0.25), GREEN);
}

#[test]
fn offsets_outside_the_ramp_hold_the_nearest_end_and_nan_is_the_start() {
    assert_eq!(sample(RED, &[], BLUE, -3.0), RED);
    assert_eq!(sample(RED, &[], BLUE, 7.0), BLUE);
    assert_eq!(sample(RED, &[], BLUE, f32::NAN), RED);
}

#[test]
fn the_model_has_the_ends_first_and_last_in_order_of_offset() {
    let stops = model(RED, &[(0.8, GREEN), (0.2, BLUE)], Color32::WHITE);
    // The offsets are f32 in the panel and f64 in the model, so compare to a close value.
    let offsets: Vec<f64> = stops.iter().map(GradientStop::offset).collect();
    let expected = [0.0, 0.2, 0.8, 1.0];
    assert!(
        offsets
            .iter()
            .zip(expected)
            .all(|(got, want)| (got - want).abs() < 1e-6),
        "{offsets:?}"
    );
    assert_eq!(stops[1].color(), flare_core::Rgba8::opaque(0, 0, 255));
    assert_eq!(stops.len(), 4);
}

#[test]
fn a_full_editor_makes_the_most_a_gradient_takes_and_positions_are_clamped() {
    let full: Vec<(f32, Color32)> = (0..MAX_INNER_STOPS)
        .map(|i| (i as f32 / MAX_INNER_STOPS as f32, RED))
        .collect();
    assert_eq!(model(RED, &full, BLUE).len(), MAX_GRADIENT_STOPS);
    let wild = model(RED, &[(-4.0, GREEN), (9.0, GREEN)], BLUE);
    assert!(
        wild.iter().all(|s| (0.0..=1.0).contains(&s.offset())),
        "offsets are clamped"
    );
}
