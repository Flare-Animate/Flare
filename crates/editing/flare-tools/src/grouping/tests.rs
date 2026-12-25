#![allow(clippy::expect_used, unused_imports)]

use crate::ops::*;
use crate::test_support::*;
use emath::{Pos2, Rect};
use flare_commands::Command;
use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId, Transform2D,
};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, PathSegment, Scene, Shape, Symbol, Timeline,
    Tween,
};
use flare_history::EditorSession;
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

#[test]
fn grouping_shapes_makes_one_symbol_instance_and_breaking_it_apart_restores_the_parts() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 6, 0.0, 0.0, 10.0, 10.0));
    let first = at(&f, 0);
    let second = add_on_new_layer(&mut f, rect_span(0, 6, 40.0, 0.0, 10.0, 10.0));
    assert!(
        group(f.session.document(), f.scene, &[first]).is_none(),
        "one shape is not a group"
    );
    let (commands, symbol) = group(f.session.document(), f.scene, &[first, second]).expect("group");
    f.session.apply(commands).expect("apply");
    let document = f.session.document();
    assert_eq!(
        document
            .symbol(symbol)
            .expect("symbol")
            .timeline()
            .layers()
            .len(),
        2
    );
    assert!(
        find_span(document, f.scene, second).is_none(),
        "the other span is gone"
    );
    assert!(matches!(
        find_span(document, f.scene, first)
            .expect("instance")
            .content(),
        Content::Instance(_)
    ));
    // The group moves as one, and breaking it apart puts each part back where it now is.
    let moved = translate(document, f.scene, first, DVec2::new(100.0, 0.0)).expect("move");
    f.session.apply(moved).expect("apply");
    let (commands, parts) = break_apart(f.session.document(), f.scene, first).expect("break apart");
    assert_eq!(parts.len(), 2);
    f.session.apply(commands).expect("apply");
    let document = f.session.document();
    // The parts take the instance's place in its keyframe: it holds simple drawing now.
    assert!(
        find_span(document, f.scene, first)
            .expect("keyframe")
            .elements()
            .all(|c| matches!(c, Content::Shape(s) if s.is_merged())),
        "the instance is gone, its drawings merged"
    );
    let mut lefts: Vec<f32> = parts
        .iter()
        .map(|p| span_bounds(document, f.scene, *p).expect("bounds").left())
        .collect();
    lefts.sort_by(f32::total_cmp);
    assert_eq!(lefts, vec![100.0, 140.0]);
    assert!(
        break_apart(document, f.scene, parts[0]).is_none(),
        "a shape cannot be broken apart"
    );
}

#[test]
fn break_apart_turns_a_drawing_object_into_simple_drawing_and_leaves_simple_drawing_alone() {
    let mut f = fixture();
    add(&mut f, object_span(0, 5, 0.0, 0.0, 5.0, 5.0));
    let at = at(&f, 0);
    let shape = |f: &Fixture| match find_element(f.session.document(), f.scene, at) {
        Some(Content::Shape(shape)) => shape.clone(),
        other => panic!("a shape, not {other:?}"),
    };
    assert!(!shape(&f).is_merged(), "drawn as an object");
    let (commands, parts) =
        break_apart_many(f.session.document(), f.scene, &[at]).expect("broken apart");
    f.session.apply(commands).expect("apply");
    assert_eq!(parts, vec![at]);
    assert!(shape(&f).is_merged(), "simple drawing now");
    assert!(
        break_apart_many(f.session.document(), f.scene, &[at]).is_none(),
        "nothing left to break apart"
    );
    assert!(f.session.undo());
    assert!(!shape(&f).is_merged(), "one undo step");
}
