#![allow(clippy::expect_used)]
use super::*;
use crate::shape::PathSegment;

fn p(t: f32, left: f32, right: f32) -> WidthPoint {
    WidthPoint::new(t, left, right)
}

#[test]
fn profiles_are_kept_within_bounds_and_uniform_ones_dropped() {
    let v = WidthProfile::new(vec![
        p(0.9, 2.0, 2.0),
        p(f32::NAN, 0.0, 0.0),
        p(-3.0, -1.0, 99.0),
        p(0.9002, 3.0, 3.0),
    ])
    .expect("varies");
    assert_eq!(
        v.points(),
        &[p(0.0, 0.0, MAX_WIDTH_FACTOR), p(0.9, 3.0, 3.0)]
    );
    assert!(
        WidthProfile::new(vec![p(0.3, 1.0, 1.0)]).is_none(),
        "all nominal is uniform"
    );
    assert!(WidthProfile::new(vec![]).is_none());
    let many: Vec<WidthPoint> = (0..1000).map(|i| p(i as f32 / 1000.0, 2.0, 2.0)).collect();
    assert_eq!(
        WidthProfile::new(many).expect("kept").points().len(),
        MAX_WIDTH_POINTS
    );
}

#[test]
fn edits_are_checked_and_refused_not_changed() {
    assert_eq!(
        WidthPoint::new(0.5, 2.0, 2.0).checked(),
        Ok(WidthPoint::new(0.5, 2.0, 2.0))
    );
    assert_eq!(
        WidthPoint::new(1.5, 1.0, 1.0).checked(),
        Err(WidthError::OutOfRange)
    );
    assert_eq!(
        WidthPoint::new(0.5, -0.1, 1.0).checked(),
        Err(WidthError::OutOfRange)
    );
    assert_eq!(
        WidthPoint::new(0.5, 17.0, 1.0).checked(),
        Err(WidthError::OutOfRange)
    );
    assert_eq!(
        WidthPoint::new(f32::INFINITY, 1.0, 1.0).checked(),
        Err(WidthError::NotFinite)
    );
    assert_eq!(
        WidthProfile::checked(vec![p(0.5, 1.0, 1.0)]),
        Ok(None),
        "uniform is no profile"
    );
    let too_many: Vec<WidthPoint> = (0..=MAX_WIDTH_POINTS)
        .map(|i| p(i as f32 / 100.0, 2.0, 2.0))
        .collect();
    assert_eq!(WidthProfile::checked(too_many), Err(WidthError::TooMany));
}

#[test]
fn the_widths_pass_through_each_point_without_overshoot() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    assert_eq!(taper.at(0.0), (0.0, 0.0));
    assert_eq!(taper.at(0.5), (1.0, 1.0));
    assert_eq!(taper.at(1.0), (0.0, 0.0));
    // Rises to the peak, falls after it, and never leaves 0..=1.
    let mut last = -1.0;
    for i in 0..=50 {
        let (w, _) = taper.at(i as f32 / 100.0);
        assert!(
            w >= last - 1e-6 && (0.0..=1.0).contains(&w),
            "rises to the peak: {w}"
        );
        last = w;
    }
    for i in 50..=100 {
        let (w, _) = taper.at(i as f32 / 100.0);
        assert!(
            w <= last + 1e-6 && (0.0..=1.0).contains(&w),
            "falls after it: {w}"
        );
        last = w;
    }
    assert!(taper.at(0.49).0 > 0.999, "flat at the peak");
    let q = WidthProfile::new(vec![p(0.25, 2.0, 0.5), p(0.75, 0.5, 2.0)]).expect("varies");
    assert_eq!(q.at(0.0), (2.0, 0.5), "holds before the first point");
    assert_eq!(q.at(1.0), (0.5, 2.0), "holds after the last");
    assert_eq!(q.at(f32::NAN), (2.0, 0.5), "a bad position is the start");
    assert_eq!(q.max_factor(), 2.0);
}

#[test]
fn points_are_added_moved_and_removed_in_order() {
    let taper = ProfilePreset::TaperBoth.profile().expect("a profile");
    let q = taper.with_point(p(0.25, 3.0, 3.0)).expect("varies");
    assert_eq!(q.index_at(0.25), Some(1));
    assert_eq!(q.points().len(), 4);
    let r = q
        .with_replaced(1, p(0.9, 3.0, 1.0))
        .expect("in range")
        .expect("varies");
    assert!(
        r.points()[1].t < 0.5 && r.points()[1].t > 0.25,
        "kept between its neighbours"
    );
    assert_eq!(
        q.with_replaced(9, p(0.5, 1.0, 1.0)),
        Err(WidthError::NoSuchPoint(9))
    );
    let one = WidthProfile::new(vec![p(0.5, 2.0, 2.0)]).expect("varies");
    assert_eq!(one.without(0), Ok(None), "nothing left is uniform");
    assert_eq!(one.without(4), Err(WidthError::NoSuchPoint(4)));
    assert_eq!(taper.preset(), Some(ProfilePreset::TaperBoth));
    assert_eq!(q.preset(), None);
}

#[test]
fn presets_have_names_and_profiles() {
    assert_eq!(
        ProfilePreset::from_key("Taper Both"),
        Some(ProfilePreset::TaperBoth)
    );
    assert_eq!(
        ProfilePreset::from_key(" taper-end "),
        Some(ProfilePreset::TaperEnd)
    );
    assert_eq!(ProfilePreset::from_key("wobbly"), None);
    for preset in ProfilePreset::ALL {
        assert_eq!(ProfilePreset::from_key(preset.key()), Some(preset));
        match preset.profile() {
            Some(profile) => assert_eq!(profile.preset(), Some(preset)),
            None => assert_eq!(preset, ProfilePreset::Uniform),
        }
    }
}

#[test]
fn profiles_tween_pointwise_or_by_resampling() {
    let a = ProfilePreset::TaperBoth.profile().expect("a profile");
    let b = ProfilePreset::Bulge.profile().expect("a profile");
    let mid = WidthProfile::lerp(Some(&a), Some(&b), 0.5).expect("varies");
    assert_eq!(mid.points().len(), 3);
    assert!((mid.at(0.0).0 - 0.2).abs() < 1e-5 && (mid.at(0.5).0 - 1.3).abs() < 1e-5);
    let c = WidthProfile::new(vec![p(0.2, 2.0, 2.0), p(0.8, 0.5, 0.5)]).expect("varies");
    let blended = WidthProfile::lerp(Some(&a), Some(&c), 0.5).expect("varies");
    for s in [0.0, 0.2, 0.5, 0.8, 1.0] {
        let want = (a.at(s).0 + c.at(s).0) * 0.5;
        assert!((blended.at(s).0 - want).abs() < 1e-4, "at {s}");
    }
    let half = WidthProfile::lerp(Some(&a), None, 0.5).expect("varies");
    assert!((half.at(0.0).0 - 0.5).abs() < 1e-5);
    assert!(
        WidthProfile::lerp(Some(&a), None, 1.0).is_none(),
        "all the way to uniform"
    );
    assert!(WidthProfile::lerp(None, None, 0.3).is_none());
}

#[test]
fn the_nearest_place_on_a_stroke_has_its_side_and_position() {
    let mut line = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(100.0, 0.0)),
    ];
    let above = place_on_stroke(&line, glamx::DVec2::new(25.0, -4.0)).expect("a place");
    assert_eq!(above.sub, 0);
    assert!((above.t - 0.25).abs() < 1e-5 && (above.distance - 4.0).abs() < 1e-9);
    assert_eq!(
        above.side, 1,
        "heading right on a y-down stage, up is on the left"
    );
    assert_eq!(
        place_on_stroke(&line, glamx::DVec2::new(25.0, 4.0))
            .expect("a place")
            .side,
        -1
    );
    let (centre, normal) = section_at(&line, 0, 0.5).expect("a section");
    assert!(
        (centre.x - 50.0).abs() < 1e-9 && normal.y < -0.99,
        "{centre:?} {normal:?}"
    );
    line.clear();
    assert!(place_on_stroke(&line, glamx::DVec2::ZERO).is_none());
}

pub(super) fn pt(x: f64, y: f64) -> flare_core::DocumentPoint {
    flare_core::DocumentPoint::new(x, y).expect("finite")
}
