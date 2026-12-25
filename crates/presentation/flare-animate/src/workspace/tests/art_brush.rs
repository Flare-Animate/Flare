//! The art and pattern brushes in the window: the Paint Brush's options choose Ink, Art or Pattern
//! and the artwork; a drag then lays the artwork along the line as one undo step.
#![allow(clippy::expect_used)]

use super::*;
use flare_core::{Rgba8, SymbolId};
use flare_document::{Content, FrameSpan, Layer, Shape, Symbol, Timeline};
use flare_input::{InputSample, PointerKind};
use flare_tools::art_brush::ArtKind;

fn pen(x: f64, y: f64) -> InputSample {
    InputSample::new(x, y, 1.0, PointerKind::Pen).expect("sample")
}

/// A workspace with one library symbol, "Dash": a 10 by 2 rectangle drawn in its first keyframe.
fn with_artwork() -> (Workspace, SymbolId) {
    let mut ws = workspace();
    let id = SymbolId::new();
    let art = Shape::rect(
        flare_core::ShapeId::new(),
        0.0,
        -1.0,
        10.0,
        2.0,
        Rgba8::opaque(0, 0, 200),
    )
    .expect("rect");
    let layer = Layer::new(
        flare_core::LayerId::new(),
        "Art",
        vec![FrameSpan::new(
            0,
            std::num::NonZeroU32::MIN,
            Content::Shape(art),
        )],
    )
    .expect("layer");
    ws.active_mut()
        .apply([flare_commands::Command::AddSymbol(Symbol::new(
            id,
            "Dash",
            Timeline::new(vec![layer]),
        ))])
        .expect("symbol");
    (ws, id)
}

/// Drags the Paint Brush along a straight line from (0, 60) to (200, 60), as the stage does.
fn drag(ws: &mut Workspace) {
    for i in 0..=20 {
        let x = f64::from(i) * 10.0;
        if let Some(steady) = ws.steady_freehand(pen(x, 60.0), 1.0) {
            ws.push_freehand(steady, 1.0);
        }
    }
    ws.finish_freehand(1.0);
}

fn contents(ws: &Workspace) -> Vec<Content> {
    ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .flat_map(|l| l.spans())
        .flat_map(|s| s.elements().cloned().collect::<Vec<_>>())
        .collect()
}

#[test]
fn with_no_artwork_chosen_a_drag_lays_nothing_and_says_so() {
    let (mut ws, _) = with_artwork();
    ws.set_tool(Tool::PaintBrush);
    ws.paint.art.kind = Some(ArtKind::Stretched);
    let before = contents(&ws).len();
    drag(&mut ws);
    assert_eq!(contents(&ws).len(), before, "nothing laid");
}

#[test]
fn a_stretched_artwork_is_laid_along_the_drag_and_undoes_in_one_step() {
    let (mut ws, id) = with_artwork();
    ws.set_tool(Tool::PaintBrush);
    ws.paint.art.kind = Some(ArtKind::Stretched);
    ws.paint.art.symbol = Some(id);
    // A drawing object of its own, so the artwork is a new element and not merged into the scene's.
    ws.paint.object_drawing = true;
    let steps = ws.active().undo_labels().count();
    drag(&mut ws);
    // The artwork's own blue shape is laid, stretched across the drag's 200 units.
    let blue = contents(&ws).into_iter().find_map(|c| match c {
        Content::Shape(s) if s.fill() == Rgba8::opaque(0, 0, 200) => Some(s),
        _ => None,
    });
    let blue = blue.expect("the artwork's shape is laid");
    let xs = blue.path().iter().filter_map(|seg| match seg {
        flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
            Some(p.as_vec().x)
        }
        _ => None,
    });
    let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
        (a.min(x), b.max(x))
    });
    assert!(
        lo < 1.0 && hi > 199.0,
        "stretched from the start to the end of the drag: {lo}..{hi}"
    );
    assert_eq!(
        ws.active().undo_labels().count(),
        steps + 1,
        "one undo step"
    );
    ws.undo();
    assert!(
        !contents(&ws)
            .iter()
            .any(|c| matches!(c, Content::Shape(s) if s.fill() == Rgba8::opaque(0, 0, 200))),
        "undo takes it away"
    );
}

#[test]
fn a_pattern_places_instances_of_the_symbol_along_the_drag() {
    let (mut ws, id) = with_artwork();
    ws.set_tool(Tool::PaintBrush);
    ws.paint.art.kind = Some(ArtKind::Pattern);
    ws.paint.art.symbol = Some(id);
    ws.paint_brush.size = 2.0;
    ws.paint.art.spacing = 1.0;
    drag(&mut ws);
    let instances = contents(&ws)
        .into_iter()
        .filter(|c| matches!(c, Content::Instance(i) if i.symbol() == id))
        .count();
    assert!(instances >= 2, "repeated along the drag: {instances}");
}
