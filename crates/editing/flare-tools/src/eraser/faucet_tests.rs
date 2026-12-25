#![allow(clippy::expect_used)]

use crate::common::SpanRef;
use crate::eraser::{faucet, faucet_part};
use crate::test_support::*;
use flare_core::{Rgba8, ShapeId};
use flare_document::{Content, FrameSpan, Shape, Stroke};
use glamx::DVec2;
use std::num::NonZeroU32;

const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);

/// A 40 by 20 rectangle at the origin with a 2-unit line, drawn merged or as an object.
fn outlined(merged: bool) -> Shape {
    Shape::rect(ShapeId::new(), 0.0, 0.0, 40.0, 20.0, RED)
        .expect("rect")
        .with_stroke(Stroke::new(2.0, BLUE).expect("stroke"))
        .merged(merged)
}

fn span_of(shape: Shape) -> FrameSpan {
    FrameSpan::new(
        0,
        NonZeroU32::new(1).expect("nonzero"),
        Content::Shape(shape),
    )
}

/// The shapes left on the fixture's layer at frame 0, in drawing order.
fn shapes(f: &Fixture) -> Vec<Shape> {
    f.session.document().scenes()[0].timeline().layers()[0]
        .spans()
        .iter()
        .flat_map(|s| s.elements())
        .filter_map(|c| match c {
            Content::Shape(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

fn element(f: &Fixture) -> SpanRef {
    SpanRef {
        layer: f.layer,
        start: 0,
        element: 0,
    }
}

#[test]
fn a_click_on_the_fill_takes_only_the_fill_and_the_line_stays() {
    let mut f = fixture();
    add(&mut f, span_of(outlined(true)));
    let commands = faucet_part(
        f.session.document(),
        f.scene,
        element(&f),
        0,
        DVec2::new(20.0, 10.0),
        &[],
    );
    f.session.apply(commands).expect("faucet");
    let left = shapes(&f);
    assert_eq!(left.len(), 1, "the line remains");
    assert!(left[0].fill_is_invisible(), "the fill is gone");
    assert!(left[0].stroke().is_some(), "the line is kept");
}

#[test]
fn a_click_on_the_line_takes_only_the_line_and_the_fill_stays() {
    let mut f = fixture();
    add(&mut f, span_of(outlined(true)));
    let commands = faucet_part(
        f.session.document(),
        f.scene,
        element(&f),
        0,
        DVec2::new(0.0, 10.0),
        &[],
    );
    f.session.apply(commands).expect("faucet");
    let left = shapes(&f);
    assert_eq!(left.len(), 1, "the fill remains");
    assert!(left[0].stroke().is_none(), "the line is gone");
    assert!(!left[0].fill_is_invisible(), "the fill is kept");
}

#[test]
fn a_faucet_click_on_a_fill_alone_deletes_the_shape_whole() {
    let mut f = fixture();
    let fill = Shape::rect(ShapeId::new(), 0.0, 0.0, 40.0, 20.0, RED)
        .expect("rect")
        .merged(true);
    add(&mut f, span_of(fill));
    let commands = faucet(
        f.session.document(),
        f.scene,
        0,
        DVec2::new(20.0, 10.0),
        None,
        &[],
    );
    assert!(!commands.is_empty(), "the fill under the click is taken");
    f.session.apply(commands).expect("faucet");
    assert!(shapes(&f).is_empty(), "nothing is left");
}

#[test]
fn a_click_away_from_the_shape_makes_no_change() {
    let mut f = fixture();
    add(&mut f, span_of(outlined(true)));
    let commands = faucet_part(
        f.session.document(),
        f.scene,
        element(&f),
        0,
        DVec2::new(500.0, 500.0),
        &[],
    );
    assert!(commands.is_empty(), "a miss makes no change");
}

#[test]
fn an_object_drawing_is_spared_unless_selected() {
    let mut f = fixture();
    let object = outlined(false);
    let id = object.id();
    add(&mut f, span_of(object));
    let spared = faucet_part(
        f.session.document(),
        f.scene,
        element(&f),
        0,
        DVec2::new(20.0, 10.0),
        &[],
    );
    assert!(spared.is_empty(), "an unselected object drawing is not cut");
    let cut = faucet_part(
        f.session.document(),
        f.scene,
        element(&f),
        0,
        DVec2::new(20.0, 10.0),
        &[id],
    );
    assert!(!cut.is_empty(), "a selected object drawing is cut");
    let rubbed = faucet(
        f.session.document(),
        f.scene,
        0,
        DVec2::new(20.0, 10.0),
        None,
        &[],
    );
    assert!(rubbed.is_empty(), "the whole-layer faucet spares it too");
}

#[test]
fn a_merged_shape_is_cut_as_before() {
    let mut f = fixture();
    add(&mut f, span_of(outlined(true)));
    let eraser = [vec![
        DVec2::new(15.0, -5.0),
        DVec2::new(25.0, -5.0),
        DVec2::new(25.0, 25.0),
        DVec2::new(15.0, 25.0),
    ]];
    let commands = crate::eraser::erase(f.session.document(), f.scene, 0, &eraser, None);
    assert!(!commands.is_empty(), "a merged shape is rubbed out");
}

#[test]
fn a_rub_spares_an_object_drawing_until_it_is_selected() {
    use crate::eraser::{EraseMode, Rub, erase_mode};
    let mut f = fixture();
    let object = outlined(false);
    let id = object.id();
    add(&mut f, span_of(object));
    let band = [vec![
        DVec2::new(15.0, -5.0),
        DVec2::new(25.0, -5.0),
        DVec2::new(25.0, 25.0),
        DVec2::new(15.0, 25.0),
    ]];
    let spared = erase_mode(
        f.session.document(),
        f.scene,
        0,
        &band,
        EraseMode::Normal,
        Rub::default(),
    );
    assert!(
        spared.is_empty(),
        "an unselected object drawing is not rubbed"
    );
    let selected = [id];
    let cut = erase_mode(
        f.session.document(),
        f.scene,
        0,
        &band,
        EraseMode::Normal,
        Rub {
            only: None,
            selected: &selected,
            start: None,
        },
    );
    assert!(!cut.is_empty(), "a selected object drawing is rubbed");
}
