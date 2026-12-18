#![allow(clippy::expect_used)]

use super::*;

const RED: Color32 = Color32::from_rgb(255, 0, 0);
const BLUE: Color32 = Color32::from_rgb(0, 0, 255);

#[test]
fn a_press_takes_the_nearest_marker_within_reach_ends_included() {
    let inner = [(0.5, Color32::WHITE)];
    assert_eq!(stop_near(&inner, 0.01, 0.05), Some(StopPick::Start));
    assert_eq!(stop_near(&inner, 0.98, 0.05), Some(StopPick::End));
    assert_eq!(stop_near(&inner, 0.52, 0.05), Some(StopPick::Inner(0)));
    assert_eq!(stop_near(&inner, 0.3, 0.05), None);
}

#[test]
fn a_stop_added_takes_the_ramps_colour_there_and_keeps_the_stops_in_order() {
    let mut inner = vec![(0.75, Color32::WHITE)];
    let added = add_stop(RED, &mut inner, BLUE, 0.25).expect("room");
    assert_eq!(added, StopPick::Inner(0), "it went before the other");
    assert_eq!(inner[0].0, 0.25);
    let colour = inner[0].1;
    assert!(colour.r() > colour.b(), "nearer the red end: {colour:?}");
    let mut full: Vec<(f32, Color32)> = (0..MAX_INNER_STOPS)
        .map(|i| (i as f32 / 20.0, RED))
        .collect();
    assert_eq!(
        add_stop(RED, &mut full, BLUE, 0.9),
        None,
        "a gradient holds no more"
    );
}

#[test]
fn sorting_follows_the_stop_being_dragged() {
    let mut inner = vec![(0.9, RED), (0.2, BLUE), (0.5, Color32::WHITE)];
    assert_eq!(sort_keeping(&mut inner, 0), StopPick::Inner(2));
    assert_eq!(
        inner.iter().map(|s| s.0).collect::<Vec<_>>(),
        [0.2, 0.5, 0.9]
    );
}
