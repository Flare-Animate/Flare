#![allow(clippy::expect_used)]
use emath::{Pos2, Rect, Vec2};

use super::*;

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
}

fn on() -> AlignSettings {
    AlignSettings {
        enabled: true,
        ..AlignSettings::default()
    }
}

#[test]
fn off_means_no_correction_and_no_lines() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    let moving = rect(102.0, 0.0, 142.0, 40.0);
    assert_eq!(
        align(moving, &[target], &AlignSettings::default(), 1.0),
        None
    );
}

#[test]
fn a_left_edge_within_reach_snaps_and_draws_its_line() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    let moving = rect(102.0, 0.0, 142.0, 40.0);
    let got = align(moving, &[target], &on(), 1.0).expect("2 px is inside 6 px");
    assert_eq!(got.delta, Vec2::new(-2.0, 0.0));
    assert!(
        got.lines
            .iter()
            .any(|l| l.vertical && (l.at - 100.0).abs() < 1e-4),
        "a vertical line at the target's left edge: {:?}",
        got.lines
    );
    assert!(
        got.lines.iter().all(|l| l.from <= 0.0 && l.to >= 200.0),
        "the line spans both boxes"
    );
}

#[test]
fn beyond_the_tolerance_nothing_snaps() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    // Every edge and centre of this box is 11 or more stage units from the target's 100, 150 and 200.
    let moving = rect(111.0, 0.0, 111.0, 40.0);
    assert_eq!(align(moving, &[target], &on(), 1.0), None);
}

#[test]
fn the_tolerance_is_in_screen_pixels_so_zoom_changes_its_reach() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    // 4 stage units from the left edge. At 1 screen px per unit that is 4 px: inside 6 px.
    // At 4 px per unit it is 16 px: outside, so the reach in stage units shrinks as zoom grows.
    let moving = rect(104.0, 0.0, 104.0, 40.0);
    assert_eq!(
        align(moving, &[target], &on(), 1.0).map(|a| a.delta.x),
        Some(-4.0)
    );
    assert_eq!(align(moving, &[target], &on(), 4.0), None);
}

#[test]
fn centres_line_up_when_edges_do_not() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    // Centre x is 150 for the target; this box's centre is 152 but its edges are far away.
    let moving = rect(132.0, 0.0, 172.0, 40.0);
    let got = align(moving, &[target], &on(), 1.0).expect("centres are 2 apart");
    assert_eq!(got.delta, Vec2::new(-2.0, 0.0));
    let edges_only = AlignSettings {
        centers: false,
        ..on()
    };
    assert_eq!(
        align(moving, &[target], &edges_only, 1.0),
        None,
        "edges alone do not reach"
    );
}

#[test]
fn each_axis_snaps_on_its_own() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    // Left edge 1 right of 100; bottom edge 4 below 200. Both are inside the Normal reach of 6.
    let moving = rect(101.0, 164.0, 141.0, 204.0);
    let got = align(moving, &[target], &on(), 1.0).expect("both axes line up");
    assert_eq!(got.delta, Vec2::new(-1.0, -4.0));
    // Close reaches 3: the bottom is out of reach, the left edge still snaps.
    let close = AlignSettings {
        tolerance: Tolerance::Close,
        ..on()
    };
    let got = align(moving, &[target], &close, 1.0).expect("the left edge is 1 away");
    assert_eq!(got.delta, Vec2::new(-1.0, 0.0));
}

#[test]
fn the_nearest_line_up_wins_when_several_are_in_reach() {
    let near = rect(100.0, 0.0, 120.0, 20.0);
    let far = rect(104.0, 50.0, 124.0, 70.0);
    let moving = rect(103.0, 200.0, 113.0, 210.0);
    let got = align(moving, &[near, far], &on(), 1.0).expect("both are in reach");
    assert_eq!(
        got.delta.x, 1.0,
        "left edge 103 to 104 is 1 away, to 100 is 3 away: the nearer"
    );
}

#[test]
fn a_move_that_is_already_aligned_still_draws_its_line_without_a_correction() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    let moving = rect(100.0, 0.0, 140.0, 40.0);
    let got = align(moving, &[target], &on(), 1.0).expect("exactly aligned");
    assert_eq!(got.delta, Vec2::ZERO);
    assert!(!got.lines.is_empty());
}

#[test]
fn nothing_to_align_with_gives_none() {
    let moving = rect(0.0, 0.0, 10.0, 10.0);
    assert_eq!(align(moving, &[], &on(), 1.0), None);
}

#[test]
fn bad_input_is_refused_not_guessed() {
    let target = rect(100.0, 100.0, 200.0, 200.0);
    let moving = rect(101.0, 0.0, 141.0, 40.0);
    assert_eq!(align(moving, &[target], &on(), 0.0), None, "no zoom");
    assert_eq!(align(moving, &[target], &on(), f32::NAN), None, "NaN zoom");
    let nan = Rect::from_min_max(Pos2::new(f32::NAN, 0.0), Pos2::new(1.0, 1.0));
    assert_eq!(align(nan, &[target], &on(), 1.0), None, "a NaN box");
    let bad_target = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(f32::INFINITY, 1.0));
    assert_eq!(
        align(moving, &[bad_target], &on(), 1.0),
        None,
        "an infinite target is skipped"
    );
}

#[test]
fn the_number_of_targets_and_lines_is_bounded() {
    let moving = rect(0.0, 0.0, 10.0, 10.0);
    // Every target lines up with the moving box's left edge, at its own height, so each would draw
    // a line; the lines are capped at MAX_LINES.
    let targets: Vec<Rect> = (0..MAX_TARGETS + 500)
        .map(|i| {
            rect(
                0.0,
                20.0 + i as f32 * 3.0,
                10.0 + i as f32,
                21.0 + i as f32 * 3.0,
            )
        })
        .collect();
    let got = align(moving, &targets, &on(), 1.0).expect("aligned on x");
    assert!(got.lines.len() <= MAX_LINES, "{} lines", got.lines.len());
    // Targets past the first MAX_TARGETS are never compared.
    let far = rect(500.0, 500.0, 510.0, 510.0);
    let mut beyond: Vec<Rect> = vec![far; MAX_TARGETS];
    beyond.push(rect(50.0, 0.0, 60.0, 10.0));
    assert_eq!(
        align(moving, &beyond, &on(), 1.0),
        None,
        "the one past the bound is never compared"
    );
}

#[test]
fn tolerance_steps_match_their_pixels() {
    assert_eq!(Tolerance::Close.screen_pixels(), 3.0);
    assert_eq!(Tolerance::Normal.screen_pixels(), 6.0);
    assert_eq!(Tolerance::Distant.screen_pixels(), 12.0);
    assert_eq!(Tolerance::default(), Tolerance::Normal);
    for (i, t) in Tolerance::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(t.index()), i);
    }
}
