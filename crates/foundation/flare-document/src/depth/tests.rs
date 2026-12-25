#![allow(clippy::expect_used)]

use flare_core::Rgba8;
use glamx::{DAffine2, DVec2};

use super::*;
use crate::{Camera, Stage};

fn stage() -> Stage {
    Stage::new(200, 100, Rgba8::WHITE).expect("stage")
}

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn a_depth_outside_the_range_is_kept_in_it_and_a_non_finite_one_reads_as_the_stage() {
    assert_eq!(clamp_depth(1.0e9), MAX_DEPTH);
    assert_eq!(clamp_depth(-1.0e9), MIN_DEPTH);
    assert_eq!(clamp_depth(f64::NAN), 0.0);
    assert_eq!(clamp_depth(f64::INFINITY), 0.0);
}

#[test]
fn parallax_is_one_on_the_stage_and_less_further_back() {
    assert_eq!(parallax(0.0), 1.0);
    assert!(parallax(100.0) < 1.0);
    assert!(parallax(1000.0) < parallax(100.0));
}

#[test]
fn keys_are_sorted_and_two_on_one_frame_or_too_many_are_refused() {
    let keys = sorted_keys(vec![DepthKey::new(9, 1.0), DepthKey::new(2, 3.0)]).expect("sorted");
    assert_eq!(keys.iter().map(DepthKey::frame).collect::<Vec<_>>(), [2, 9]);
    assert_eq!(
        sorted_keys(vec![DepthKey::new(4, 1.0), DepthKey::new(4, 2.0)]),
        Err(DepthError::Duplicate(4))
    );
    let many = (0..=u32::try_from(MAX_DEPTH_KEYS).expect("fits")).map(|f| DepthKey::new(f, 0.0));
    assert_eq!(sorted_keys(many.collect()), Err(DepthError::TooMany));
}

#[test]
fn a_layer_without_keys_has_its_own_depth_and_keys_tween_linearly_and_hold_outside() {
    let layer = crate::Layer::new(flare_core::LayerId::new(), "bg", Vec::new())
        .expect("layer")
        .with_depth(300.0);
    assert_eq!(layer.depth_at(7), 300.0);

    let keyed = layer
        .with_depth_keys(vec![DepthKey::new(2, 0.0), DepthKey::new(6, 400.0)])
        .expect("keys");
    assert_eq!(keyed.depth_at(0), 0.0, "held before the first key");
    assert_eq!(keyed.depth_at(2), 0.0);
    assert_eq!(keyed.depth_at(4), 200.0, "halfway between the keys");
    assert_eq!(keyed.depth_at(6), 400.0);
    assert_eq!(keyed.depth_at(90), 400.0, "held after the last key");
}

#[test]
fn a_depth_of_zero_is_the_stage_view_exactly() {
    let camera = Camera::new(
        flare_core::DocumentPoint::new(30.0, 20.0).expect("point"),
        2.0,
        0.3,
    )
    .expect("camera");
    let stage = stage();
    let plain = camera.view(&stage);
    assert_eq!(camera.view_at_depth(&stage, 0.0), Some(plain));
}

#[test]
fn a_camera_at_rest_draws_a_layer_at_any_depth_as_it_is() {
    let stage = stage();
    let rest = Camera::centered(&stage);
    let view = rest.view_at_depth(&stage, 800.0).expect("drawn");
    for p in [DVec2::ZERO, DVec2::new(170.0, 40.0)] {
        assert!(close(view.transform_point2(p), p), "{p:?}");
    }
}

#[test]
fn a_pan_moves_a_deep_layer_by_its_parallax_and_a_point_on_the_stage_plane_by_the_pan() {
    let stage = stage();
    let moved = Camera::new(
        flare_core::DocumentPoint::new(100.0, 50.0).expect("point"),
        1.0,
        0.0,
    )
    .expect("camera");
    let far = 1000.0;
    let view = moved.view_at_depth(&stage, far).expect("drawn");
    let p = DVec2::new(100.0, 50.0);
    let landed = view.transform_point2(p);
    let shift = landed - p;
    // The centre is the stage's middle, so the camera is at rest and the layer does not move.
    assert!(close(shift, DVec2::ZERO), "{shift:?}");

    let panned = Camera::new(
        flare_core::DocumentPoint::new(120.0, 50.0).expect("point"),
        1.0,
        0.0,
    )
    .expect("camera");
    let stage_move = panned.view(&stage).transform_point2(p) - p;
    let deep_move = panned
        .view_at_depth(&stage, far)
        .expect("drawn")
        .transform_point2(p)
        - p;
    assert!(stage_move.x < 0.0, "the stage moves with the pan");
    assert!(
        (deep_move.x / stage_move.x - parallax(far)).abs() < 1e-9,
        "{deep_move:?} against {stage_move:?}"
    );
}

#[test]
fn a_camera_that_has_reached_a_layer_does_not_draw_it_and_an_attached_layer_stays_put() {
    let stage = stage();
    let zoomed = Camera::new(
        flare_core::DocumentPoint::new(100.0, 50.0).expect("point"),
        100.0,
        0.0,
    )
    .expect("camera");
    assert!(zoomed.view_at_depth(&stage, -500.0).is_none());

    let layer = crate::Layer::new(flare_core::LayerId::new(), "hud", Vec::new())
        .expect("layer")
        .with_depth(800.0)
        .with_attached(true);
    assert_eq!(
        zoomed.layer_view(&stage, &layer, 0),
        Some(DAffine2::IDENTITY)
    );
}
