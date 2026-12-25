use super::*;

fn mark(start: u32, duration: u32, motion: bool, depth: f64) -> Mark {
    Mark {
        start,
        duration,
        motion,
        depth,
    }
}

fn frames(keys: &[DepthKey]) -> Vec<(u32, f64)> {
    keys.iter().map(|k| (k.frame(), k.depth())).collect()
}

#[test]
fn no_depth_means_no_keys() {
    assert!(depth_keys(vec![mark(0, 5, false, 0.0)]).is_empty());
}

#[test]
fn a_motion_tween_is_the_line_between_its_keyframes() {
    let keys = depth_keys(vec![mark(0, 10, true, -3.0), mark(10, 2, false, -39.0)]);
    // The first keyframe runs straight to the second; the second holds its value.
    assert_eq!(frames(&keys), vec![(0, -3.0), (10, -39.0), (11, -39.0)]);
}

#[test]
fn a_held_keyframe_keeps_its_depth_to_its_last_frame() {
    let keys = depth_keys(vec![mark(0, 4, false, 7.0), mark(4, 1, false, 20.0)]);
    assert_eq!(frames(&keys), vec![(0, 7.0), (3, 7.0), (4, 20.0)]);
}

#[test]
fn a_motion_tween_with_a_gap_after_it_holds() {
    let keys = depth_keys(vec![mark(0, 3, true, 5.0), mark(9, 1, false, 0.0)]);
    assert_eq!(frames(&keys), vec![(0, 5.0), (2, 5.0), (9, 0.0)]);
}
