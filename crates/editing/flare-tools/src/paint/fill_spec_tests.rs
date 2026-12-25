#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::{BitmapId, DocumentPoint};
use flare_document::{
    Bitmap, GradientError, GradientKind, GradientStop, MAX_GRADIENT_STOPS, Spread,
};
use glamx::{DAffine2, DVec2};

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite")
}

fn stop(offset: f64, color: Rgba8) -> GradientStop {
    GradientStop::new(offset, color).expect("stop")
}

fn picture(id: BitmapId, side: u32) -> Bitmap {
    let pixels = vec![255u8; (side * side * 4) as usize];
    Bitmap::new(id, "picture", side, side, pixels).expect("bitmap")
}

fn with_picture(f: &mut Fixture, bitmap: Bitmap) {
    f.session
        .apply([Command::AddBitmap(bitmap)])
        .expect("add bitmap");
}

fn shape_at(f: &Fixture) -> Shape {
    match find_element(f.session.document(), f.scene, at(f, 0)) {
        Some(Content::Shape(shape)) => shape.clone(),
        other => panic!("shape expected, got {other:?}"),
    }
}

fn set(f: &mut Fixture, spec: &FillSpec) -> Result<bool, FillError> {
    let commands = set_fill(f.session.document(), f.scene, at(f, 0), spec)?;
    Ok(match commands {
        Some(commands) => {
            f.session.apply(commands).expect("the checked fill applies");
            true
        }
        None => false,
    })
}

fn linear(stops: Vec<GradientStop>) -> FillSpec {
    FillSpec::Gradient {
        kind: GradientKind::Linear,
        from: point(0.0, 0.0),
        to: point(10.0, 0.0),
        spread: Spread::Pad,
        stops,
    }
}

#[test]
fn a_radial_gradient_with_stops_is_set_and_undone_as_one_step() {
    let mut f = rect_fixture();
    let spec = FillSpec::Gradient {
        kind: GradientKind::Radial,
        from: point(5.0, 5.0),
        to: point(9.0, 5.0),
        spread: Spread::Reflect,
        stops: vec![
            stop(0.0, RED),
            stop(0.5, Rgba8::opaque(0, 255, 0)),
            stop(1.0, Rgba8::opaque(0, 0, 255)),
        ],
    };
    assert_eq!(set(&mut f, &spec), Ok(true));
    let gradient = shape_at(&f).gradient().expect("a gradient");
    assert_eq!(gradient.kind(), GradientKind::Radial);
    assert_eq!(gradient.spread(), Spread::Reflect);
    assert_eq!(gradient.stops().len(), 3);
    assert_eq!(
        set(&mut f, &spec),
        Ok(false),
        "the same fill changes nothing"
    );
    assert!(f.session.undo());
    assert!(
        shape_at(&f).gradient().is_none(),
        "one undo removes the whole fill"
    );
}

#[test]
fn a_gradient_must_have_between_two_and_sixteen_stops() {
    let mut f = rect_fixture();
    let before = f.session.document().clone();
    assert_eq!(
        set(&mut f, &linear(vec![stop(0.0, RED)])),
        Err(FillError::Gradient(GradientError::StopCount { got: 1 }))
    );
    let many: Vec<GradientStop> = (0..=MAX_GRADIENT_STOPS)
        .map(|i| stop(i as f64 / MAX_GRADIENT_STOPS as f64, RED))
        .collect();
    assert_eq!(
        set(&mut f, &linear(many)),
        Err(FillError::Gradient(GradientError::StopCount {
            got: MAX_GRADIENT_STOPS + 1
        }))
    );
    assert_eq!(
        f.session.document(),
        &before,
        "a refused fill changes nothing"
    );
}

#[test]
fn stops_out_of_order_are_refused() {
    let mut f = rect_fixture();
    assert_eq!(
        set(&mut f, &linear(vec![stop(0.8, RED), stop(0.1, BLUE)])),
        Err(FillError::Gradient(GradientError::Unsorted))
    );
}

#[test]
fn a_gradient_across_a_point_is_refused() {
    let mut f = rect_fixture();
    let spec = FillSpec::Gradient {
        kind: GradientKind::Linear,
        from: point(1.0, 1.0),
        to: point(1.0, 1.0),
        spread: Spread::Pad,
        stops: vec![stop(0.0, RED), stop(1.0, BLUE)],
    };
    assert_eq!(
        set(&mut f, &spec),
        Err(FillError::Gradient(GradientError::SamePoint))
    );
}

#[test]
fn a_bitmap_fill_uses_a_picture_in_the_library() {
    let mut f = rect_fixture();
    let id = BitmapId::new();
    with_picture(&mut f, picture(id, 4));
    let spec = FillSpec::Bitmap {
        bitmap: id,
        transform: Transform2D::new(DAffine2::from_scale(DVec2::splat(2.0))).expect("finite"),
        tiled: true,
        smooth: false,
    };
    assert_eq!(set(&mut f, &spec), Ok(true));
    let fill = shape_at(&f).bitmap_fill().expect("a bitmap fill");
    assert_eq!(
        (fill.bitmap(), fill.tiled(), fill.smooth()),
        (id, true, false)
    );
    assert!(shape_at(&f).gradient().is_none());
    assert!(f.session.undo());
    assert!(shape_at(&f).bitmap_fill().is_none());
}

#[test]
fn a_picture_missing_from_the_library_is_refused() {
    let mut f = rect_fixture();
    let missing = BitmapId::new();
    let spec = FillSpec::Bitmap {
        bitmap: missing,
        transform: Transform2D::IDENTITY,
        tiled: false,
        smooth: true,
    };
    assert_eq!(set(&mut f, &spec), Err(FillError::MissingBitmap(missing)));
}

#[test]
fn a_huge_picture_is_refused_as_a_fill() {
    let mut f = rect_fixture();
    let id = BitmapId::new();
    // 2049 by 2049 is just past the fill's bound and well inside the library's.
    with_picture(&mut f, picture(id, 2049));
    let spec = FillSpec::Bitmap {
        bitmap: id,
        transform: Transform2D::IDENTITY,
        tiled: true,
        smooth: true,
    };
    assert_eq!(
        set(&mut f, &spec),
        Err(FillError::BitmapTooLarge {
            name: "picture".into(),
            pixels: 2049 * 2049
        })
    );
    assert!(shape_at(&f).bitmap_fill().is_none());
}

#[test]
fn a_bitmap_transform_that_flattens_the_picture_is_refused() {
    let mut f = rect_fixture();
    let id = BitmapId::new();
    with_picture(&mut f, picture(id, 4));
    let flat = Transform2D::new(DAffine2::from_scale(DVec2::new(0.0, 1.0))).expect("finite");
    let spec = FillSpec::Bitmap {
        bitmap: id,
        transform: flat,
        tiled: true,
        smooth: true,
    };
    assert_eq!(
        set(&mut f, &spec),
        Err(FillError::BitmapFill(BitmapFillError::Singular))
    );
}

#[test]
fn only_a_shape_takes_a_fill() {
    let f = rect_fixture();
    let beyond = SpanRef {
        layer: f.layer,
        start: 0,
        element: 3,
    };
    assert_eq!(
        set_fill(f.session.document(), f.scene, beyond, &FillSpec::Solid(RED)),
        Err(FillError::NotAShape)
    );
}

#[test]
fn a_solid_fill_drops_a_gradient_or_picture() {
    let mut f = rect_fixture();
    assert_eq!(
        set(&mut f, &linear(vec![stop(0.0, RED), stop(1.0, BLUE)])),
        Ok(true)
    );
    assert_eq!(set(&mut f, &FillSpec::Solid(BLUE)), Ok(true));
    assert!(shape_at(&f).gradient().is_none());
    assert_eq!(shape_at(&f).fill(), BLUE);
}

#[test]
fn a_stop_is_an_offset_and_a_colour_and_bad_ones_are_named() {
    assert_eq!(
        parse_stop("0.25:#ff8000"),
        Ok(GradientStop::new(0.25, Rgba8::opaque(255, 128, 0)).expect("stop"))
    );
    assert_eq!(parse_stop("1:#00000080").map(|s| s.color().a), Ok(0x80));
    for bad in [
        "0.5",
        "x:#ff0000",
        "NaN:#ff0000",
        "1.5:#ff0000",
        "0.5:red",
        "-0.1:#000000",
    ] {
        assert!(parse_stop(bad).is_err(), "{bad} must be refused");
    }
}

#[test]
fn points_matrices_and_names_are_parsed_or_refused() {
    assert_eq!(
        parse_point("3, -4.5"),
        DocumentPoint::new(3.0, -4.5).map_err(|e| e.to_string())
    );
    for bad in ["1", "1,2,3", "NaN,0", "inf,0", "a,b"] {
        assert!(parse_point(bad).is_err(), "{bad} must be refused");
    }
    assert!(parse_matrix("1,0,0,1,5,6").is_ok());
    assert!(parse_matrix("1,0,0,1,5").is_err());
    assert!(parse_matrix("1,0,0,NaN,5,6").is_err());
    assert_eq!(parse_spread("repeat"), Ok(Spread::Repeat));
    assert!(parse_spread("mirror").is_err());
    assert_eq!(parse_kind("radial"), Ok(GradientKind::Radial));
    assert!(parse_kind("conic").is_err());
}

#[test]
fn an_angled_gradient_runs_along_the_angle_through_the_middle() {
    // A 10 by 10 square: 45 degrees runs corner to corner at 100 percent.
    let mut f = rect_fixture();
    let spec = FillSpec::AngledGradient {
        degrees: 45.0,
        length_percent: 100.0,
        spread: Spread::Pad,
        stops: vec![stop(0.0, RED), stop(1.0, BLUE)],
    };
    assert!(set(&mut f, &spec).expect("sets"));
    let g = shape_at(&f).gradient().expect("a gradient");
    let (from, to) = (g.from().as_vec(), g.to().as_vec());
    // The corners themselves: the box's projection onto the 45 degree direction is its diagonal.
    assert!((from - DVec2::new(0.0, 0.0)).length() < 1e-3, "{from}");
    assert!((to - DVec2::new(10.0, 10.0)).length() < 1e-3, "{to}");
    // 90 is straight down, half the length is half as long.
    let (a, b) = angled_points((0.0, 0.0), (10.0, 10.0), 90.0, 50.0).expect("points");
    assert!((a.as_vec() - DVec2::new(5.0, 2.5)).length() < 1e-9);
    assert!((b.as_vec() - DVec2::new(5.0, 7.5)).length() < 1e-9);
}

#[test]
fn a_bad_angle_or_length_or_empty_bounds_change_nothing() {
    let mut f = rect_fixture();
    let make = |degrees: f64, length_percent: f64| FillSpec::AngledGradient {
        degrees,
        length_percent,
        spread: Spread::Pad,
        stops: vec![stop(0.0, RED), stop(1.0, BLUE)],
    };
    assert_eq!(
        set(&mut f, &make(f64::NAN, 100.0)),
        Err(FillError::BadAngle)
    );
    assert_eq!(set(&mut f, &make(10.0, 0.0)), Err(FillError::BadAngle));
    assert_eq!(set(&mut f, &make(10.0, 401.0)), Err(FillError::BadAngle));
    assert!(shape_at(&f).gradient().is_none());
    assert_eq!(
        angled_points((1.0, 1.0), (1.0, 1.0), 0.0, 100.0),
        Err(FillError::NoBounds)
    );
}

#[test]
fn a_drawing_tool_paints_its_new_shape_with_a_gradient_at_an_angle_or_a_picture() {
    let mut f = rect_fixture();
    let id = BitmapId::new();
    with_picture(&mut f, picture(id, 4));
    let drawn = shape_at(&f);
    let angled = FillSpec::AngledGradient {
        degrees: 90.0,
        length_percent: 100.0,
        spread: Spread::Pad,
        stops: vec![stop(0.0, Rgba8::opaque(0, 0, 0)), stop(1.0, BLUE)],
    };
    let painted = painted_shape(f.session.document(), &drawn, &angled).expect("angled");
    assert!(painted.gradient().is_some(), "a gradient fill");
    let picked = FillSpec::Bitmap {
        bitmap: id,
        transform: Transform2D::IDENTITY,
        tiled: true,
        smooth: false,
    };
    let painted = painted_shape(f.session.document(), &drawn, &picked).expect("picture");
    assert!(painted.bitmap_fill().is_some(), "a picture fill");
    assert_eq!(shape_at(&f), drawn, "the document itself is not changed");
}

#[test]
fn a_drawing_tool_refuses_a_gradient_with_one_stop_or_a_picture_not_in_the_library() {
    let f = rect_fixture();
    let drawn = shape_at(&f);
    let one = FillSpec::AngledGradient {
        degrees: 0.0,
        length_percent: 100.0,
        spread: Spread::Pad,
        stops: vec![stop(0.0, BLUE)],
    };
    assert!(painted_shape(f.session.document(), &drawn, &one).is_err());
    let missing = BitmapId::new();
    let picked = FillSpec::Bitmap {
        bitmap: missing,
        transform: Transform2D::IDENTITY,
        tiled: false,
        smooth: false,
    };
    assert_eq!(
        painted_shape(f.session.document(), &drawn, &picked),
        Err(FillError::MissingBitmap(missing))
    );
}
