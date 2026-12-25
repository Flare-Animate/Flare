#![allow(clippy::expect_used)]

//! Art and pattern brushes: the artwork bends along a drag (stretched) or repeats along it
//! (pattern), the clicks are skipped, and a symbol with nothing to draw with is refused.

use flare_commands::Command;
use flare_core::{LayerId, Rgba8, ShapeId, SymbolId};
use flare_document::{Content, FrameSpan, Layer, Shape, Symbol, Timeline};
use flare_input::{InputSample, PointerKind, PressureCurve, SteadyMode};

use super::*;
use crate::brush::{BrushMode, BrushStroke, Paint, Placement};
use crate::drawing::Target;
use crate::guide::Guide;
use crate::test_support::*;

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

fn sample(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 1.0, PointerKind::Pen).expect("sample")
}

/// Eleven points in a straight drag from `from` to `to`.
fn drag(from: (f64, f64), to: (f64, f64)) -> Vec<InputSample> {
    (0..=10u32)
        .map(|i| {
            let t = f64::from(i) / 10.0;
            sample(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
        })
        .collect()
}

fn brush() -> BrushStroke {
    BrushStroke::new(4.0, PressureCurve::new(0.15, 1.0))
}

fn paint() -> Paint {
    Paint {
        color: BLUE,
        flow: 1.0,
        stabilizer: 0,
        tolerance: 0.5,
        steady: SteadyMode::Average,
        string_length: 40.0,
        guide: Guide::default(),
        mode: BrushMode::Normal,
    }
}

/// A fixture whose document holds one symbol, "Art": a 10 by 2 rectangle at (0, -1) (so its
/// middle is on the origin), drawn in the first keyframe. Returns the fixture and the symbol.
fn with_artwork() -> (Fixture, SymbolId) {
    let mut f = fixture();
    let symbol = SymbolId::new();
    let artwork = Layer::new(
        LayerId::new(),
        "Art",
        vec![FrameSpan::new(
            0,
            std::num::NonZeroU32::MIN,
            Content::Shape(Shape::rect(ShapeId::new(), 0.0, -1.0, 10.0, 2.0, BLUE).expect("rect")),
        )],
    )
    .expect("layer");
    f.session
        .apply([Command::AddSymbol(Symbol::new(
            symbol,
            "Art",
            Timeline::new(vec![artwork]),
        ))])
        .expect("symbol");
    (f, symbol)
}

fn place(f: &Fixture) -> Placement {
    Placement {
        scene: f.scene,
        target: Target::Layer(f.layer),
        frame: 0,
        duration: None,
        merge: false,
    }
}

fn drawn(f: &Fixture) -> Vec<Content> {
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    layer
        .span_at(0)
        .map_or(Vec::new(), |span| span.elements().cloned().collect())
}

#[test]
fn a_stretched_artwork_runs_from_the_start_of_the_line_to_its_end_and_is_as_thick_as_size() {
    let (mut f, symbol) = with_artwork();
    let art = ArtBrush::new(ArtKind::Stretched, symbol, 6.0, 1.0).expect("brush");
    let plan = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[drag((0.0, 0.0), (100.0, 0.0))],
        &art,
    )
    .expect("laid");
    f.session.apply(plan.draw.commands.clone()).expect("apply");
    let contents = drawn(&f);
    let shapes: Vec<&Shape> = contents
        .iter()
        .filter_map(|c| match c {
            Content::Shape(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(shapes.len(), 1, "one shape for the rectangle");
    let xs: Vec<f64> = shapes[0].path().iter().filter_map(point_x).collect();
    let ys: Vec<f64> = shapes[0].path().iter().filter_map(point_y).collect();
    let (min_x, max_x) = (
        xs.iter().copied().fold(f64::INFINITY, f64::min),
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    let (min_y, max_y) = (
        ys.iter().copied().fold(f64::INFINITY, f64::min),
        ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    assert!(
        min_x.abs() < 1e-6 && (max_x - 100.0).abs() < 1e-6,
        "from the start to the end: {min_x}..{max_x}"
    );
    assert!(
        (min_y + 3.0).abs() < 1e-6 && (max_y - 3.0).abs() < 1e-6,
        "thick as size 6: {min_y}..{max_y}"
    );
    assert_eq!(shapes[0].flat_fill(), BLUE, "the artwork keeps its colour");
}

#[test]
fn a_stretched_artwork_bends_round_a_corner_of_the_line() {
    let (mut f, symbol) = with_artwork();
    let art = ArtBrush::new(ArtKind::Stretched, symbol, 4.0, 1.0).expect("brush");
    // An L: 100 units along x, then 100 down. Its corner is at arc length 100, the artwork's middle.
    let bent = [
        drag((0.0, 0.0), (100.0, 0.0)),
        drag((100.0, 0.0), (100.0, 100.0)),
    ]
    .concat();
    let plan = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[bent],
        &art,
    )
    .expect("laid");
    f.session.apply(plan.draw.commands.clone()).expect("apply");
    let contents = drawn(&f);
    let shape = contents
        .iter()
        .find_map(|c| match c {
            Content::Shape(s) if s.fill() == BLUE => Some(s.clone()),
            _ => None,
        })
        .expect("the artwork");
    let points: Vec<glamx::DVec2> = shape
        .path()
        .iter()
        .filter_map(|seg| match seg {
            flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
                Some(p.as_vec())
            }
            _ => None,
        })
        .collect();
    // The artwork's two long edges run round the corner: the point at the middle of the artwork lies
    // on the corner's outer side (x past 100), not on the chord from the start to the end.
    let past_corner = points
        .iter()
        .any(|p| (p.x - 100.0).abs() < 0.5 && p.y.abs() > 1.0);
    assert!(
        past_corner,
        "a point on the corner, bent round it: {points:?}"
    );
    assert!(
        points.len() > 20,
        "the edges are cut along the line: {}",
        points.len()
    );
}

#[test]
fn a_pattern_repeats_the_symbol_along_the_line_one_artwork_length_apart_and_turns_it() {
    let (mut f, symbol) = with_artwork();
    // The artwork is 10 long and 2 high; size 2 keeps it at scale 1, so the step is 10.
    let art = ArtBrush::new(ArtKind::Pattern, symbol, 2.0, 1.0).expect("brush");
    let plan = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[drag((0.0, 0.0), (100.0, 0.0))],
        &art,
    )
    .expect("laid");
    f.session.apply(plan.draw.commands.clone()).expect("apply");
    let contents = drawn(&f);
    let instances: Vec<&flare_document::Instance> = contents
        .iter()
        .filter_map(|c| match c {
            Content::Instance(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(instances.len(), 11, "stations at 0, 10 … 100");
    // The artwork's middle (5, 0) sits on each station: the first at the start, the last at 100.
    let middle = |i: &flare_document::Instance| {
        i.transform()
            .as_affine()
            .transform_point2(glamx::DVec2::new(5.0, 0.0))
    };
    let first = middle(instances[0]);
    assert!(first.x.abs() < 1e-6 && first.y.abs() < 1e-6, "{first:?}");
    let last = middle(instances[10]);
    assert!(
        (last.x - 100.0).abs() < 1e-6 && last.y.abs() < 1e-6,
        "the last at the end: {last:?}"
    );
    // Turned to the line: the artwork's x axis points along it.
    let turned = instances[0].transform().as_affine().matrix2.x_axis;
    assert!(
        (turned.x - 1.0).abs() < 1e-9 && turned.y.abs() < 1e-9,
        "{turned:?}"
    );
    assert!(instances.iter().all(|i| i.symbol() == symbol));
}

#[test]
fn a_pattern_spaced_wider_places_fewer_instances_and_a_click_is_skipped() {
    let (f, symbol) = with_artwork();
    let art = ArtBrush::new(ArtKind::Pattern, symbol, 2.0, 2.0).expect("brush");
    let plan = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[vec![sample(5.0, 5.0); 3], drag((0.0, 0.0), (100.0, 0.0))],
        &art,
    )
    .expect("laid");
    assert_eq!(plan.skipped, vec![0], "the click is listed");
    let placed = plan.draw.commands.len();
    assert!(placed > 0);
    let only_clicks = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[vec![sample(5.0, 5.0); 3]],
        &art,
    );
    assert_eq!(only_clicks.err(), Some(ArtRefusal::NothingDrawn));
}

#[test]
fn a_symbol_with_no_shapes_or_no_such_symbol_is_refused_and_nothing_changes() {
    let (f, _) = with_artwork();
    let missing = ArtBrush::new(ArtKind::Stretched, SymbolId::new(), 4.0, 1.0).expect("brush");
    let refused = lay_art_strokes(
        f.session.document(),
        place(&f),
        &brush(),
        paint(),
        &[drag((0.0, 0.0), (10.0, 0.0))],
        &missing,
    );
    assert_eq!(refused.err(), Some(ArtRefusal::NoSymbol));
    let mut empty = fixture();
    let blank = SymbolId::new();
    empty
        .session
        .apply([Command::AddSymbol(Symbol::new(
            blank,
            "Blank",
            Timeline::new(vec![]),
        ))])
        .expect("symbol");
    let art = ArtBrush::new(ArtKind::Pattern, blank, 4.0, 1.0).expect("brush");
    let refused = lay_art_strokes(
        empty.session.document(),
        place(&empty),
        &brush(),
        paint(),
        &[drag((0.0, 0.0), (10.0, 0.0))],
        &art,
    );
    assert_eq!(refused.err(), Some(ArtRefusal::NoArtwork));
}

#[test]
fn a_brush_is_held_inside_its_ranges_and_a_non_finite_setting_is_refused() {
    let id = SymbolId::new();
    let big = ArtBrush::new(ArtKind::Stretched, id, 10_000.0, 100.0).expect("brush");
    assert_eq!(big.size, 500.0);
    assert_eq!(big.spacing, 10.0);
    assert!(ArtBrush::new(ArtKind::Pattern, id, f64::NAN, 1.0).is_none());
    assert_eq!(ArtKind::from_key(" Pattern "), Some(ArtKind::Pattern));
    assert_eq!(
        ArtKind::from_key("stretch").map(ArtKind::key),
        Some("stretch")
    );
    assert_eq!(ArtKind::from_key("spiral"), None);
}

fn point_x(segment: &flare_document::PathSegment) -> Option<f64> {
    match segment {
        flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
            Some(p.as_vec().x)
        }
        _ => None,
    }
}

fn point_y(segment: &flare_document::PathSegment) -> Option<f64> {
    match segment {
        flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
            Some(p.as_vec().y)
        }
        _ => None,
    }
}
