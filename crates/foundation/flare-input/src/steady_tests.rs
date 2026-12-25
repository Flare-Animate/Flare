#![allow(clippy::expect_used)]

use super::*;

fn pen(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 0.5, PointerKind::Pen).expect("sample")
}

fn distance(a: InputSample, b: InputSample) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[test]
fn the_modes_are_named_for_the_command_line_and_found_by_name() {
    for mode in SteadyMode::ALL {
        assert_eq!(SteadyMode::from_key(mode.key()), Some(mode));
    }
    assert_eq!(SteadyMode::from_key("rope"), None);
}

#[test]
fn off_and_a_zero_strength_hand_samples_through() {
    for steady in [
        Steady::new(SteadyMode::Off, 20, 50.0, 1.0),
        Steady::new(SteadyMode::Average, 1, 50.0, 1.0),
        Steady::new(SteadyMode::String, 20, 0.0, 1.0),
    ] {
        let mut steady = steady;
        assert!(!steady.is_on());
        let s = pen(3.0, 4.0);
        assert_eq!(steady.push(s), Some(s));
        assert!(steady.finish().is_empty());
    }
}

#[test]
fn a_string_holds_the_line_until_it_is_taut_and_then_trails_by_its_length() {
    let mut steady = Steady::new(SteadyMode::String, 0, 20.0, 1.0);
    assert_eq!(steady.push(pen(0.0, 0.0)), Some(pen(0.0, 0.0)));
    // A wobble inside the string's reach never reaches the line.
    for (x, y) in [(5.0, 3.0), (-8.0, 2.0), (10.0, -10.0)] {
        assert_eq!(steady.push(pen(x, y)), None);
    }
    let line = steady.push(pen(50.0, 0.0)).expect("pulled");
    assert!(
        (line.x - 30.0).abs() < 1e-9 && line.y.abs() < 1e-9,
        "{line:?}"
    );
    let (tail, at) = steady.string().expect("string");
    assert_eq!(tail, line);
    assert_eq!(at, pen(50.0, 0.0));
    // The stroke ends where the line is, not at the pen.
    assert!(steady.finish().is_empty());
}

#[test]
fn a_string_is_as_long_on_screen_at_any_zoom() {
    let steady = Steady::new(SteadyMode::String, 0, 40.0, 4.0);
    assert_eq!(steady.string_length(), Some(10.0));
    let longest = Steady::new(SteadyMode::String, 0, 1.0e9, 1.0);
    assert_eq!(longest.string_length(), Some(MAX_STRING_LENGTH));
}

#[test]
fn an_average_does_not_move_for_a_repeated_sample_or_for_time() {
    let mut steady = Steady::new(SteadyMode::Average, 8, 0.0, 1.0);
    assert!(steady.push(pen(0.0, 0.0)).is_some());
    assert!(steady.push(pen(30.0, 0.0)).is_some());
    assert_eq!(steady.push(pen(30.0, 0.0)), None);
    assert!(steady.tick(1.0).is_empty());
    assert!(!steady.catching_up());
    let last = steady.finish().last().copied().expect("runs on to the pen");
    assert!(distance(last, pen(30.0, 0.0)) < 1e-9);
}

#[test]
fn catching_up_brings_the_line_to_a_still_pen_over_time() {
    let mut steady = Steady::new(SteadyMode::CatchUp, 10, 0.0, 1.0);
    steady.push(pen(0.0, 0.0));
    let trailing = steady.push(pen(100.0, 0.0)).expect("moves");
    assert!(distance(trailing, pen(100.0, 0.0)) > 40.0);
    assert!(steady.catching_up());
    // A short pause moves it part of the way, a longer one all of it.
    let part = steady.tick(0.05);
    assert!(!part.is_empty() && part.len() < 10, "{}", part.len());
    let mut rest = Vec::new();
    for _ in 0..20 {
        rest.extend(steady.tick(0.05));
    }
    let end = rest.last().copied().expect("caught up");
    assert!(distance(end, pen(100.0, 0.0)) < 1e-9);
    assert!(!steady.catching_up());
    assert!(steady.tick(1.0).is_empty());
}

#[test]
fn a_hitch_in_the_frames_does_not_snap_the_line_to_the_pen() {
    let mut steady = Steady::new(SteadyMode::CatchUp, 30, 0.0, 1.0);
    steady.push(pen(0.0, 0.0));
    steady.push(pen(100.0, 0.0));
    assert!(steady.tick(5.0).len() < 30);
    assert!(steady.tick(f64::NAN).is_empty());
    assert!(steady.tick(-1.0).is_empty());
}

#[test]
fn a_whole_stroke_is_steadied_the_same_way_with_no_pauses() {
    let samples: Vec<InputSample> = (0..40)
        .map(|i| pen(f64::from(i) * 3.0, if i % 2 == 0 { 4.0 } else { -4.0 }))
        .collect();
    let on_string = steady_all(&samples, SteadyMode::String, 0, 12.0);
    assert!(on_string.iter().skip(3).all(|s| s.y.abs() < 4.0));
    let averaged = steady_all(&samples, SteadyMode::Average, 6, 0.0);
    let caught = steady_all(&samples, SteadyMode::CatchUp, 6, 0.0);
    assert_eq!(averaged, caught);
    assert_eq!(steady_all(&samples, SteadyMode::Off, 6, 12.0), samples);
}
