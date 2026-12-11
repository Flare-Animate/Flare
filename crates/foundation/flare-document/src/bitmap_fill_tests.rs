#![allow(clippy::expect_used)]

use flare_core::{BitmapId, Transform2D};
use glamx::DAffine2;

use super::*;

#[test]
fn a_bitmap_fill_keeps_its_bitmap_transform_and_flags() {
    let id = BitmapId::new();
    let transform =
        Transform2D::new(DAffine2::from_scale(glamx::DVec2::splat(2.0))).expect("finite");
    let fill = BitmapFill::new(id, transform, true, false).expect("fill");
    assert_eq!(fill.bitmap(), id);
    assert_eq!(fill.transform(), transform);
    assert!(fill.tiled());
    assert!(!fill.smooth());
}

#[test]
fn a_transform_that_flattens_the_picture_is_refused() {
    let flat = Transform2D::new(DAffine2::from_scale(glamx::DVec2::new(1.0, 0.0))).expect("finite");
    assert_eq!(
        BitmapFill::new(BitmapId::new(), flat, false, true),
        Err(BitmapFillError::Singular)
    );
    let mirrored =
        Transform2D::new(DAffine2::from_scale(glamx::DVec2::new(-1.0, 1.0))).expect("finite");
    assert!(BitmapFill::new(BitmapId::new(), mirrored, false, true).is_ok());
}
