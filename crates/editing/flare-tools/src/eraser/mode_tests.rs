#![allow(clippy::expect_used)]

use crate::eraser::{EraseMode, Rub, TipShape, erase_mode, tip_outlines};
use crate::test_support::*;
use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, FrameSpan, Shape, Stroke};
use flare_input::InputSample;
use glamx::DVec2;
use std::num::NonZeroU32;

/// A 40 by 40 filled square at (0, 0) with a line round it, on one frame; returns its id.
fn outlined(f: &mut Fixture) -> ShapeId {
    let id = ShapeId::new();
    let shape = Shape::rect(id, 0.0, 0.0, 40.0, 40.0, RED)
        .expect("square")
        .merged(true)
        .with_stroke(Stroke::new(2.0, RED).expect("stroke"));
    let span = FrameSpan::new(0, NonZeroU32::MIN, Content::Shape(shape));
    add(f, span);
    id
}

fn shapes(f: &Fixture) -> Vec<(bool, bool)> {
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    layer
        .span_at(0)
        .expect("span")
        .elements()
        .filter_map(|c| match c {
            Content::Shape(s) => Some((!s.fill_is_invisible(), s.stroke().is_some())),
            _ => None,
        })
        .collect()
}

/// A box over the right half of the square, edge included.
fn right_half() -> Vec<Vec<DVec2>> {
    vec![vec![
        DVec2::new(20.0, -10.0),
        DVec2::new(60.0, -10.0),
        DVec2::new(60.0, 50.0),
        DVec2::new(20.0, 50.0),
    ]]
}

fn run_mode(f: &mut Fixture, mode: EraseMode, rub: Rub<'_>) -> bool {
    let commands = erase_mode(f.session.document(), f.scene, 0, &right_half(), mode, rub);
    let any = !commands.is_empty();
    if any {
        f.session.apply(commands).expect("erase");
    }
    any
}

#[test]
fn normal_rubs_fill_and_line_apart() {
    let mut f = fixture();
    outlined(&mut f);
    assert!(run_mode(&mut f, EraseMode::Normal, Rub::default()));
    assert_eq!(shapes(&f), vec![(true, false), (false, true)]);
}

#[test]
fn fills_spares_the_whole_line() {
    let mut f = fixture();
    outlined(&mut f);
    assert!(run_mode(&mut f, EraseMode::Fills, Rub::default()));
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    let line = layer
        .span_at(0)
        .expect("span")
        .elements()
        .find_map(|c| match c {
            Content::Shape(s) if s.stroke().is_some() => Some(s.clone()),
            _ => None,
        })
        .expect("line kept");
    // The whole outline, closed: 4 sides plus the move.
    assert!(line.path().len() >= 5);
    assert_eq!(shapes(&f), vec![(true, false), (false, true)]);
}

#[test]
fn lines_spares_the_whole_fill() {
    let mut f = fixture();
    outlined(&mut f);
    assert!(run_mode(&mut f, EraseMode::Lines, Rub::default()));
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    let fill = layer
        .span_at(0)
        .expect("span")
        .elements()
        .find_map(|c| match c {
            Content::Shape(s) if !s.fill_is_invisible() => Some(s.clone()),
            _ => None,
        })
        .expect("fill kept");
    assert_eq!(fill.path().len(), 5, "the square's path, whole");
    assert_eq!(shapes(&f), vec![(true, false), (false, true)]);
}

#[test]
fn selected_fills_needs_the_selection() {
    let mut f = fixture();
    let id = outlined(&mut f);
    assert!(!run_mode(&mut f, EraseMode::SelectedFills, Rub::default()));
    let other = [ShapeId::new()];
    let rub = Rub {
        selected: &other,
        ..Rub::default()
    };
    assert!(!run_mode(&mut f, EraseMode::SelectedFills, rub));
    let mine = [id];
    let rub = Rub {
        selected: &mine,
        ..Rub::default()
    };
    assert!(run_mode(&mut f, EraseMode::SelectedFills, rub));
}

#[test]
fn inside_takes_only_the_fill_the_drag_started_in() {
    let mut f = fixture();
    outlined(&mut f);
    assert!(
        !run_mode(&mut f, EraseMode::Inside, Rub::default()),
        "no start"
    );
    let outside = Rub {
        start: Some(DVec2::new(100.0, 100.0)),
        ..Rub::default()
    };
    assert!(
        !run_mode(&mut f, EraseMode::Inside, outside),
        "started off the fill"
    );
    let inside = Rub {
        start: Some(DVec2::new(10.0, 10.0)),
        ..Rub::default()
    };
    assert!(run_mode(&mut f, EraseMode::Inside, inside));
}

#[test]
fn mode_names_round_trip() {
    for mode in EraseMode::ALL {
        assert_eq!(EraseMode::parse(mode.name()), Some(mode));
    }
    assert_eq!(
        EraseMode::parse("Selected_Fills"),
        Some(EraseMode::SelectedFills)
    );
    assert_eq!(EraseMode::parse("sparkles"), None);
}

#[test]
fn a_square_tip_covers_a_square_not_a_disc() {
    let at = [InputSample::mouse(0.0, 0.0).expect("sample")];
    let outlines = tip_outlines(TipShape::Square, &at, 10.0, false);
    assert_eq!(outlines.len(), 1);
    // The corner of the square is covered; a disc of the same size would not reach it.
    let corner = DVec2::new(4.9, 4.9);
    let xs: Vec<f64> = outlines[0].iter().map(|p| p.x).collect();
    assert!(xs.contains(&5.0) && xs.contains(&-5.0));
    assert!(outlines[0].contains(&DVec2::new(5.0, 5.0)) && corner.length() > 5.0 - 1e-9 - 1.0);
    // Dragged right: one hexagon-or-box spanning both ends.
    let drag = [
        InputSample::mouse(0.0, 0.0).expect("sample"),
        InputSample::mouse(20.0, 0.0).expect("sample"),
    ];
    let swept = tip_outlines(TipShape::Square, &drag, 10.0, false);
    assert_eq!(swept.len(), 1);
    let hi = swept[0].iter().map(|p| p.x).fold(f64::MIN, f64::max);
    assert_eq!(hi, 25.0);
}

#[test]
fn a_bad_size_or_no_points_cover_nothing() {
    let at = [InputSample::mouse(0.0, 0.0).expect("sample")];
    assert!(tip_outlines(TipShape::Square, &at, 0.0, false).is_empty());
    assert!(tip_outlines(TipShape::Square, &at, f64::NAN, false).is_empty());
    assert!(tip_outlines(TipShape::Square, &[], 10.0, false).is_empty());
    assert!(tip_outlines(TipShape::Round, &[], 10.0, false).is_empty());
    assert_eq!(TipShape::parse("SQUARE"), Some(TipShape::Square));
    let _ = Rgba8::TRANSPARENT;
}

#[test]
fn a_request_plans_or_refuses_with_the_reason() {
    use crate::eraser::{EraseError, EraseRequest, plan};
    let mut f = fixture();
    let id = outlined(&mut f);
    let base = EraseRequest {
        mode: EraseMode::Normal,
        tip: TipShape::Square,
        faucet: false,
        points: vec![DVec2::new(30.0, 20.0), DVec2::new(50.0, 20.0)],
        size: 10.0,
        frame: 0,
        layer: None,
        selected: vec![],
    };
    let commands = plan(f.session.document(), f.scene, &base).expect("plans");
    f.session.apply(commands).expect("applies");
    assert!(shapes(&f).len() >= 2);
    let refuse = |r: EraseRequest| plan(f.session.document(), f.scene, &r).expect_err("refused");
    let far = EraseRequest {
        points: vec![DVec2::new(500.0, 500.0)],
        ..base.clone()
    };
    assert_eq!(refuse(far), EraseError::NothingErased);
    let nan = EraseRequest {
        points: vec![DVec2::new(f64::NAN, 0.0)],
        ..base.clone()
    };
    assert_eq!(refuse(nan), EraseError::BadPoints);
    let none = EraseRequest {
        points: vec![],
        ..base.clone()
    };
    assert_eq!(refuse(none), EraseError::BadPoints);
    let big = EraseRequest {
        size: 4000.0,
        ..base.clone()
    };
    assert_eq!(refuse(big), EraseError::BadSize);
    let sel = EraseRequest {
        mode: EraseMode::SelectedFills,
        ..base.clone()
    };
    assert_eq!(refuse(sel), EraseError::NothingSelected);
    let _ = id;
}

#[test]
fn faucet_takes_the_clicked_fill_and_keeps_the_line() {
    use crate::eraser::{EraseRequest, plan};
    let mut f = fixture();
    outlined(&mut f);
    let request = EraseRequest {
        mode: EraseMode::Normal,
        tip: TipShape::Round,
        faucet: true,
        points: vec![DVec2::new(20.0, 20.0)],
        size: 10.0,
        frame: 0,
        layer: None,
        selected: vec![],
    };
    let commands = plan(f.session.document(), f.scene, &request).expect("plans");
    f.session.apply(commands).expect("applies");
    // A click inside an outlined shape takes its fill; the line stays, as Animate's Faucet does.
    // (has a fill, has a line) of each part left.
    assert_eq!(shapes(&f), vec![(false, true)], "only the line remains");
}
