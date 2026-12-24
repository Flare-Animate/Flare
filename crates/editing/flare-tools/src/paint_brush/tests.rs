#![allow(clippy::expect_used)]

use flare_core::Rgba8;
use flare_document::{Content, MAX_WIDTH_POINTS, Shape};
use flare_input::{InputSample, PointerKind, PressureCurve};

use super::*;
use crate::brush::{BrushMode, BrushStroke, LayRefusal, Paint, Placement, Taper};
use crate::drawing::Target;
use crate::test_support::*;

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn sample(x: f64, y: f64, pressure: f32) -> InputSample {
    InputSample::new(x, y, pressure, PointerKind::Pen).expect("sample")
}

/// A straight drag of eleven points from `from` to `to`, at each pressure in `pressures` (one
/// for every point, or the last one repeated).
fn drag(from: (f64, f64), to: (f64, f64), pressures: &[f32]) -> Vec<InputSample> {
    (0..=10u32)
        .map(|i| {
            let t = f64::from(i) / 10.0;
            let p = pressures
                .get(i as usize)
                .or(pressures.last())
                .copied()
                .unwrap_or(1.0);
            sample(
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t,
                p,
            )
        })
        .collect()
}

fn brush(width: f64) -> BrushStroke {
    BrushStroke::new(width, PressureCurve::new(0.15, 1.0))
}

fn paint_of(flow: f32) -> (Rgba8, f32) {
    (BLUE, flow)
}

fn line(brush: &BrushStroke, samples: &[InputSample]) -> Shape {
    let (color, flow) = paint_of(1.0);
    paint_stroke_shape(brush, samples, color, flow, 0.5)
        .expect("valid")
        .expect("a line")
}

#[test]
fn a_click_lays_no_line() {
    let still = vec![sample(5.0, 5.0, 1.0); 3];
    let got = paint_stroke_shape(&brush(8.0), &still, BLUE, 1.0, 0.5).expect("valid");
    assert!(got.is_none());
}

#[test]
fn a_drag_at_one_pressure_is_a_plain_line_at_the_brush_width() {
    let shape = line(&brush(10.0), &drag((0.0, 0.0), (100.0, 0.0), &[1.0]));
    let stroke = shape.stroke().expect("a stroke");
    assert!((stroke.width() - 10.0).abs() < 1e-9);
    assert_eq!(stroke.color(), BLUE);
    assert!(shape.width().is_none(), "one width is no profile");
    assert_eq!(shape.fill().a, 0, "the line is painted by its stroke alone");
}

#[test]
fn pressure_makes_the_width_profile_follow_the_hand() {
    let pressures = [1.0, 1.0, 1.0, 1.0, 1.0, 0.15, 0.15, 0.15, 0.15, 0.15, 0.15];
    let shape = line(&brush(10.0), &drag((0.0, 0.0), (200.0, 0.0), &pressures));
    let profile = shape.width().expect("a profile");
    let (start, _) = profile.at(0.0);
    let (middle, _) = profile.at(0.75);
    assert!(start > 0.9, "full pressure at the start: {start}");
    assert!(middle < 0.3, "light pressure at three quarters: {middle}");
    assert!(profile.points().len() <= MAX_WIDTH_POINTS);
}

#[test]
fn tapers_narrow_both_ends_and_leave_the_middle_whole() {
    let tapered = BrushStroke {
        taper: Taper::new(40.0, 40.0),
        ..brush(10.0)
    };
    let shape = line(&tapered, &drag((0.0, 0.0), (200.0, 0.0), &[1.0]));
    let profile = shape.width().expect("a profile");
    assert!(profile.at(0.0).0 < 0.5, "the start tapers");
    assert!(profile.at(1.0).0 < 0.5, "the end tapers");
    assert!(profile.at(0.5).0 > 0.95, "the middle keeps its width");
}

#[test]
fn flow_is_the_stroke_opacity_and_is_kept_in_range() {
    let samples = drag((0.0, 0.0), (100.0, 0.0), &[1.0]);
    let half = paint_stroke_shape(&brush(8.0), &samples, BLUE, 0.5, 0.5)
        .expect("valid")
        .expect("line");
    assert!((half.stroke().expect("stroke").opacity() - 0.5).abs() < 1e-9);
    for bad in [f32::NAN, 7.0, -1.0] {
        let shape = paint_stroke_shape(&brush(8.0), &samples, BLUE, bad, 0.5)
            .expect("valid")
            .expect("line");
        let opacity = shape.stroke().expect("stroke").opacity();
        assert!((0.0..=1.0).contains(&opacity), "{bad} gave {opacity}");
    }
}

#[test]
fn a_width_that_is_not_positive_lays_nothing() {
    let samples = drag((0.0, 0.0), (100.0, 0.0), &[1.0]);
    let got = paint_stroke_shape(&brush(0.0), &samples, BLUE, 1.0, 0.5).expect("valid");
    assert!(got.is_none());
}

#[test]
fn a_long_wobbling_line_keeps_within_the_profile_limit() {
    let samples: Vec<InputSample> = (0..2000)
        .map(|i| {
            let x = f64::from(i) * 0.5;
            let y = (f64::from(i) * 0.37).sin() * 20.0;
            sample(x, y, 0.2 + 0.8 * ((f64::from(i) * 0.9).sin().abs() as f32))
        })
        .collect();
    let shape = line(&brush(6.0), &samples);
    let profile = shape.width().expect("a profile");
    assert!(profile.points().len() <= MAX_WIDTH_POINTS);
    assert!(profile.points().windows(2).all(|w| w[0].t < w[1].t));
}

fn fixture_shapes(f: &Fixture) -> Vec<Shape> {
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    let span = layer.span_at(0).expect("keyframe");
    (0..span.element_count())
        .filter_map(|i| match span.element(i) {
            Some(Content::Shape(shape)) => Some(shape.clone()),
            _ => None,
        })
        .collect()
}

fn place(f: &Fixture, merge: bool) -> Placement {
    Placement {
        scene: f.scene,
        target: Target::Layer(f.layer),
        frame: 0,
        duration: None,
        merge,
    }
}

fn paint() -> Paint {
    Paint {
        color: BLUE,
        flow: 1.0,
        stabilizer: 0,
        tolerance: 0.5,
        steady: flare_input::SteadyMode::Average,
        string_length: 40.0,
        guide: crate::guide::Guide::default(),
        mode: BrushMode::Normal,
    }
}

#[test]
fn every_line_joins_the_keyframe_in_one_undo_step() {
    let mut f = fixture();
    let strokes = [
        drag((0.0, 0.0), (100.0, 0.0), &[1.0]),
        drag((0.0, 50.0), (100.0, 80.0), &[0.4]),
    ];
    let plan = lay_paint_strokes(
        f.session.document(),
        place(&f, false),
        &brush(8.0),
        paint(),
        &strokes,
    )
    .expect("laid");
    assert_eq!(plan.draw.placed.len(), 2);
    f.session.apply(plan.draw.commands.clone()).expect("apply");
    let drawn = fixture_shapes(&f);
    assert_eq!(drawn.len(), 2);
    assert!(
        drawn
            .iter()
            .all(|s| s.stroke().is_some() && s.fill().a == 0)
    );
    assert!(
        drawn[1].width().is_some(),
        "the pressed-light line has a profile"
    );
    assert!(f.session.undo());
    assert!(
        f.session.document().scenes()[0].timeline().layers()[0]
            .span_at(0)
            .is_none()
    );
}

#[test]
fn clicks_are_skipped_and_listed_and_nothing_drawn_is_refused() {
    let f = fixture();
    let still = vec![sample(5.0, 5.0, 1.0); 3];
    let plan = lay_paint_strokes(
        f.session.document(),
        place(&f, false),
        &brush(8.0),
        paint(),
        &[still.clone(), drag((0.0, 0.0), (50.0, 0.0), &[1.0])],
    )
    .expect("laid");
    assert_eq!(plan.skipped, vec![0]);
    let refused = lay_paint_strokes(
        f.session.document(),
        place(&f, false),
        &brush(8.0),
        paint(),
        &[still],
    );
    assert_eq!(refused.err(), Some(LayRefusal::NothingDrawn));
    let none = lay_paint_strokes(
        f.session.document(),
        place(&f, false),
        &brush(8.0),
        paint(),
        &[],
    );
    assert_eq!(none.err(), Some(LayRefusal::NoStrokes));
}

#[test]
fn merge_drawing_marks_the_lines_as_merged() {
    let mut f = fixture();
    let strokes = [drag((0.0, 0.0), (100.0, 0.0), &[1.0])];
    let plan = lay_paint_strokes(
        f.session.document(),
        place(&f, true),
        &brush(8.0),
        paint(),
        &strokes,
    )
    .expect("laid");
    f.session.apply(plan.draw.commands.clone()).expect("apply");
    assert!(fixture_shapes(&f).iter().all(Shape::is_merged));
}

#[test]
fn the_options_lay_their_width_curve_and_tapers_and_keep_to_range() {
    let options = PaintBrushOptions {
        size: 9999.0,
        light: -3.0,
        taper: Taper::new(30.0, 0.0),
    };
    let stroke = options.stroke();
    assert!(
        (stroke.width - *SIZE_RANGE.end()).abs() < 1e-9,
        "{}",
        stroke.width
    );
    assert_eq!(stroke.curve.min(), 0.0);
    assert_eq!(stroke.taper, Taper::new(30.0, 0.0));
    let nan = PaintBrushOptions {
        size: f64::NAN,
        light: f32::NAN,
        ..PaintBrushOptions::default()
    }
    .stroke();
    assert!((nan.width - PaintBrushOptions::default().size).abs() < 1e-9);
    assert!((nan.curve.min() - PaintBrushOptions::default().light).abs() < 1e-6);
}

#[test]
fn the_preview_line_is_the_centre_the_shape_is_laid_on_with_its_widths() {
    let pressures = [1.0, 1.0, 1.0, 1.0, 1.0, 0.15, 0.15, 0.15, 0.15, 0.15, 0.15];
    let samples = drag((0.0, 0.0), (200.0, 0.0), &pressures);
    let line = paint_line(&brush(10.0), &samples, 0.5).expect("a line");
    assert_eq!(line.centre.len(), line.factors.len());
    let first = line.factors.first().copied().expect("first");
    let last = line.factors.last().copied().expect("last");
    assert!(first > 0.9 && last < 0.3, "{first} {last}");
    assert!(paint_line(&brush(10.0), &[sample(1.0, 1.0, 1.0); 3], 0.5).is_none());
}
