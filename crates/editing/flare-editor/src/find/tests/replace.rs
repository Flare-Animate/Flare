use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::Rgba8;
use flare_document::{
    Content, FrameSpan, Gradient, GradientKind, GradientStop, PlayMode, Playback, Shape, Spread,
    Stroke, Symbol, TextSource, Timeline, Tween,
};

use super::*;

fn replace_all(doc: &Document, query: &Query, with: &With) -> Result<Replacement, FindError> {
    replace(doc, 0, query, with, ReplaceWhich::All, &mut fake_reshape)
}

#[test]
fn text_replacement_changes_scene_and_symbol_as_one_undo_step() {
    let inner = SymbolId::new();
    let shape_id = ShapeId::new();
    let symbol_shape = Shape::rect(shape_id, 0.0, 0.0, 4.0, 4.0, RED)
        .expect("rect")
        .with_text(text_source("hello world", "Arial"))
        .with_stroke(Stroke::new(2.0, BLUE).expect("stroke"));
    let scene_shape = text_shape("hello there", "Arial", GREEN);
    let scene_shape_id = scene_shape.id();
    let doc = document(
        vec![scene(
            "Main",
            vec![layer("Greeting", vec![span(Content::Shape(scene_shape))])],
        )],
        vec![Symbol::new(
            inner,
            "Label",
            Timeline::new(vec![layer(
                "Inside",
                vec![span(Content::Shape(symbol_shape))],
            )]),
        )],
    );
    let query = Query::text("hello", TextOptions::default(), Scope::Document).expect("query");
    let with = With::text("goodbye").expect("with");
    let planned = replace_all(&doc, &query, &with).expect("replace");
    assert_eq!(planned.report.replaced, 2);
    assert_eq!(planned.report.skipped, 0);
    assert!(planned.commands.iter().any(|command| matches!(
        command,
        Command::ReplaceSymbolTimeline { symbol, .. } if *symbol == inner
    )));
    let mut session = session_apply(doc.clone(), planned.commands);
    let scene_shape =
        match session.document().scenes()[0].timeline().layers()[0].spans()[0].content() {
            Content::Shape(shape) => shape.clone(),
            other => panic!("expected shape, got {other:?}"),
        };
    assert_eq!(scene_shape.id(), scene_shape_id);
    assert_eq!(scene_shape.text().expect("text").text(), "goodbye there");
    assert_eq!(scene_shape.fill(), GREEN);
    let symbol_shape = match session
        .document()
        .symbol(inner)
        .expect("symbol")
        .timeline()
        .layers()[0]
        .spans()[0]
        .content()
    {
        Content::Shape(shape) => shape.clone(),
        other => panic!("expected shape, got {other:?}"),
    };
    assert_eq!(symbol_shape.id(), shape_id);
    assert_eq!(symbol_shape.text().expect("text").text(), "goodbye world");
    assert_eq!(
        symbol_shape.stroke().expect("stroke").color(),
        BLUE,
        "paint is kept across reshapes"
    );
    assert!(session.undo(), "one undo step reverts both timelines");
    assert_eq!(
        match session.document().scenes()[0].timeline().layers()[0].spans()[0].content() {
            Content::Shape(shape) => shape.text().expect("text").text().to_owned(),
            _ => String::new(),
        },
        "hello there"
    );
    assert_eq!(
        match session
            .document()
            .symbol(inner)
            .expect("symbol")
            .timeline()
            .layers()[0]
            .spans()[0]
            .content()
        {
            Content::Shape(shape) => shape.text().expect("text").text().to_owned(),
            _ => String::new(),
        },
        "hello world"
    );
}

#[test]
fn layer_names_are_replaced_in_scenes_and_symbols() {
    let sym = SymbolId::new();
    let doc = document(
        vec![scene(
            "Main",
            vec![layer(
                "Old Layer",
                vec![span(Content::Shape(text_shape("keep", "Arial", RED)))],
            )],
        )],
        vec![Symbol::new(
            sym,
            "S",
            Timeline::new(vec![layer("Old Inside", vec![])]),
        )],
    );
    let query = Query::text("Old", TextOptions::default(), Scope::Document).expect("query");
    let with = With::text("New").expect("with");
    let planned = replace_all(&doc, &query, &with).expect("replace");
    assert_eq!(planned.report.replaced, 2);
    assert!(planned.commands.iter().any(|command| matches!(
        command,
        Command::UpdateLayer {
            change: flare_commands::LayerChange::Name(name),
            ..
        } if name == "New Layer"
    )));
    let session = session_apply(doc, planned.commands);
    assert_eq!(
        session.document().scenes()[0].timeline().layers()[0].name(),
        "New Layer"
    );
    assert_eq!(
        session
            .document()
            .symbol(sym)
            .expect("symbol")
            .timeline()
            .layers()[0]
            .name(),
        "New Inside"
    );
}

#[test]
fn regex_replacement_expands_groups_and_only_replaces_one_target() {
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape(
                    "abc 123 def 456",
                    "Arial",
                    RED,
                )))],
            )],
        )],
        vec![],
    );
    let query = Query::text(
        r"([a-z]+) (\d+)",
        TextOptions {
            regex: true,
            ..TextOptions::default()
        },
        Scope::Scene,
    )
    .expect("query");
    let planned = replace(
        &doc,
        0,
        &query,
        &With::text("$2-$1").expect("with"),
        ReplaceWhich::All,
        &mut fake_reshape,
    )
    .expect("replace");
    assert_eq!(planned.report.replaced, 1, "one text field, two matches");
    let session = session_apply(doc.clone(), planned.commands);
    assert_eq!(
        match session.document().scenes()[0].timeline().layers()[0].spans()[0].content() {
            Content::Shape(shape) => shape.text().expect("text").text().to_owned(),
            _ => String::new(),
        },
        "123-abc 456-def"
    );

    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape("foo boo", "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("o", TextOptions::default(), Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query).hits;
    assert_eq!(hits.len(), 4);
    let target = hits[1].target();
    let planned = replace(
        &doc,
        0,
        &query,
        &With::text("0").expect("with"),
        ReplaceWhich::Only(target),
        &mut fake_reshape,
    )
    .expect("single replace");
    assert_eq!(planned.report.replaced, 1);
    let session = session_apply(doc.clone(), planned.commands);
    assert_eq!(
        match session.document().scenes()[0].timeline().layers()[0].spans()[0].content() {
            Content::Shape(shape) => shape.text().expect("text").text().to_owned(),
            _ => String::new(),
        },
        "fo0 boo"
    );
    let stale = replace(
        &doc,
        0,
        &Query::text("zzz", TextOptions::default(), Scope::Scene).expect("query"),
        &With::text("x").expect("with"),
        ReplaceWhich::Only(target),
        &mut fake_reshape,
    )
    .expect_err("there is no such hit");
    assert_eq!(stale, FindError::NotThere);
}

#[test]
fn empty_and_too_long_replacements_are_skipped_with_notes() {
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "Name",
                vec![span(Content::Shape(text_shape("hi", "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("hi", TextOptions::default(), Scope::Scene).expect("query");
    let planned = replace_all(&doc, &query, &With::text("   ").expect("with")).expect("replace");
    assert_eq!(planned.report.replaced, 0);
    assert_eq!(planned.report.skipped, 1);
    assert!(planned.commands.is_empty());
    assert!(planned.report.notes[0].contains("empty"));

    let query = Query::text("Name", TextOptions::default(), Scope::Scene).expect("query");
    let long_name = "x".repeat(300);
    let planned =
        replace_all(&doc, &query, &With::text(&long_name).expect("with")).expect("replace");
    assert_eq!(planned.report.skipped, 1);
    assert!(planned.report.notes[0].contains("256"));
    assert!(planned.commands.is_empty());

    let text = "a".repeat(10_000);
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape(&text, "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("a", TextOptions::default(), Scope::Scene).expect("query");
    let planned = replace_all(&doc, &query, &With::text("aa").expect("with")).expect("replace");
    assert_eq!(planned.report.replaced, 0);
    assert_eq!(planned.report.skipped, 1);
    assert!(planned.report.notes[0].contains("10000"));
    assert!(planned.commands.is_empty());
}

#[test]
fn reshape_failure_is_skipped_and_noted() {
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape("hi", "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("hi", TextOptions::default(), Scope::Scene).expect("query");
    let mut calls = 0;
    let mut failing = |source: &TextSource, old: &Shape| {
        calls += 1;
        assert_eq!(source.text(), "bye");
        let _ = old;
        Err(String::from("the font could not be laid out"))
    };
    let planned = replace(
        &doc,
        0,
        &query,
        &With::text("bye").expect("with"),
        ReplaceWhich::All,
        &mut failing,
    )
    .expect("plan");
    assert_eq!(calls, 1);
    assert_eq!(planned.report.replaced, 0);
    assert_eq!(planned.report.skipped, 1);
    assert!(planned.commands.is_empty());
    assert!(planned.report.notes[0].contains("the font could not be laid out"));
}

#[test]
fn font_replacement_reshapes_and_keeps_gradient_stroke_and_identity() {
    let gradient =
        Gradient::linear(point(0.0, 0.0), point(4.0, 0.0), RED, GREEN).expect("gradient");
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 4.0, 4.0, BLUE)
        .expect("rect")
        .with_gradient(gradient.clone())
        .with_stroke(Stroke::new(3.0, RED).expect("stroke"))
        .with_text(text_source("Title", "Arial"));
    let shape_id = shape.id();
    let doc = document(
        vec![scene(
            "S",
            vec![layer("L", vec![span(Content::Shape(shape))])],
        )],
        vec![],
    );
    let query = Query::font("arial", Scope::Scene).expect("query");
    let mut reshape = |source: &TextSource, old: &Shape| {
        assert_eq!(source.family(), "Inter");
        assert_eq!(source.text(), "Title");
        assert_eq!(old.id(), shape_id);
        fake_reshape(source, old)
    };
    let planned = replace(
        &doc,
        0,
        &query,
        &With::font("Inter").expect("with"),
        ReplaceWhich::All,
        &mut reshape,
    )
    .expect("replace");
    assert_eq!(planned.report.replaced, 1);
    assert_eq!(planned.report.skipped, 0);
    let session = session_apply(doc, planned.commands);
    let Content::Shape(shape) =
        session.document().scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("expected shape");
    };
    assert_eq!(shape.id(), shape_id);
    assert_eq!(shape.text().expect("text").family(), "Inter");
    assert_eq!(shape.gradient().expect("gradient"), gradient);
    assert_eq!(shape.stroke().expect("stroke").color(), RED);
    assert_eq!(shape.fill(), BLUE);
}

#[test]
fn color_replacement_keeps_alpha_and_handles_gradients_and_strokes() {
    let gradient = Gradient::new(
        GradientKind::Radial,
        point(0.0, 0.0),
        point(4.0, 0.0),
        Spread::Reflect,
        &[
            GradientStop::new(0.0, Rgba8::new(255, 0, 0, 40)).expect("stop"),
            GradientStop::new(0.5, GREEN).expect("stop"),
            GradientStop::new(1.0, Rgba8::new(255, 0, 0, 200)).expect("stop"),
        ],
    )
    .expect("gradient");
    let solid = Shape::rect(
        ShapeId::new(),
        0.0,
        0.0,
        5.0,
        5.0,
        Rgba8::new(255, 0, 0, 128),
    )
    .expect("rect")
    .with_stroke(
        Stroke::new(2.0, Rgba8::new(255, 0, 0, 90))
            .expect("stroke")
            .with_opacity(0.5),
    );
    let radial = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, BLUE)
        .expect("rect")
        .with_gradient(gradient.clone())
        .with_stroke(Stroke::new(2.0, GREEN).expect("stroke"));
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![
                    span(Content::Shape(solid)),
                    FrameSpan::new(1, NonZeroU32::MIN, Content::Shape(radial)),
                ],
            )],
        )],
        vec![],
    );
    let query = Query::color(RED, Scope::Scene);
    let with = With::color(BLUE);
    let planned = replace_all(&doc, &query, &with).expect("replace");
    assert_eq!(planned.report.replaced, 3);
    assert_eq!(planned.report.skipped, 0);
    let session = session_apply(doc.clone(), planned.commands);
    let layers = session.document().scenes()[0].timeline().layers();
    let spans = layers[0].spans();
    let Content::Shape(solid) = spans[0].content() else {
        panic!("expected solid");
    };
    assert_eq!(solid.fill(), Rgba8::new(0, 0, 255, 128));
    let stroke = solid.stroke().expect("stroke");
    assert_eq!(stroke.color(), Rgba8::new(0, 0, 255, 90));
    assert_eq!(stroke.opacity(), 0.5);
    let Content::Shape(radial) = spans[1].content() else {
        panic!("expected gradient");
    };
    assert_eq!(radial.fill(), BLUE, "the solid fallback is left alone");
    let recoloured = radial.gradient().expect("gradient");
    assert_eq!(recoloured.kind(), GradientKind::Radial);
    assert_eq!(recoloured.spread(), Spread::Reflect);
    assert_eq!(recoloured.from(), point(0.0, 0.0));
    assert_eq!(recoloured.to(), point(4.0, 0.0));
    let stops: Vec<(f64, Rgba8)> = recoloured
        .stops()
        .iter()
        .map(|stop| (stop.offset(), stop.color()))
        .collect();
    assert_eq!(
        stops,
        vec![
            (0.0, Rgba8::new(0, 0, 255, 40)),
            (0.5, GREEN),
            (1.0, Rgba8::new(0, 0, 255, 200)),
        ]
    );
    assert_eq!(radial.stroke().expect("stroke").color(), GREEN);

    let hits = search(&doc, 0, &query).hits;
    let stroke_hit = hits
        .iter()
        .find(|hit| hit.field == Field::Stroke)
        .expect("stroke hit")
        .target();
    let planned = replace(
        &doc,
        0,
        &query,
        &with,
        ReplaceWhich::Only(stroke_hit),
        &mut fake_reshape,
    )
    .expect("single replace");
    assert_eq!(planned.report.replaced, 1);
    let session = session_apply(doc, planned.commands);
    let Content::Shape(solid) =
        session.document().scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("expected solid");
    };
    assert_eq!(solid.fill(), Rgba8::new(255, 0, 0, 128), "fill stays red");
    assert_eq!(
        solid.stroke().expect("stroke").color(),
        Rgba8::new(0, 0, 255, 90)
    );
}

#[test]
fn symbol_replacement_swaps_instances_and_skips_cycles() {
    let inner = SymbolId::new();
    let outer = SymbolId::new();
    let alt = SymbolId::new();
    let playback = Playback {
        mode: PlayMode::PlayOnce,
        first_frame: 3,
    };
    let scene_instance = instance(inner).with_playback(playback);
    let outer_instance = instance(inner).with_playback(Playback {
        mode: PlayMode::SingleFrame,
        first_frame: 1,
    });
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "Scene",
                vec![span(Content::Instance(scene_instance))],
            )],
        )],
        vec![
            Symbol::new(inner, "Inner", Timeline::default()),
            Symbol::new(
                outer,
                "Outer",
                Timeline::new(vec![layer(
                    "Inside",
                    vec![span(Content::Instance(outer_instance))],
                )]),
            ),
            Symbol::new(alt, "Alt", Timeline::default()),
        ],
    );
    let query = Query::symbol(inner, Scope::Document);
    let cyclic = replace_all(&doc, &query, &With::symbol(outer)).expect("replace");
    assert_eq!(cyclic.report.replaced, 1);
    assert_eq!(cyclic.report.skipped, 1);
    assert!(
        cyclic
            .report
            .notes
            .iter()
            .any(|note| note.contains("can't contain itself")),
        "{:?}",
        cyclic.report.notes
    );
    assert!(
        !cyclic
            .commands
            .iter()
            .any(|command| matches!(command, Command::ReplaceSymbolTimeline { .. }))
    );
    let session = session_apply(doc.clone(), cyclic.commands);
    let Content::Instance(instance) =
        session.document().scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("expected instance");
    };
    assert_eq!(instance.symbol(), outer);
    assert_eq!(instance.playback(), playback);
    let Content::Instance(inside) = session
        .document()
        .symbol(outer)
        .expect("outer")
        .timeline()
        .layers()[0]
        .spans()[0]
        .content()
    else {
        panic!("expected instance");
    };
    assert_eq!(
        inside.symbol(),
        inner,
        "outer is not made to contain itself"
    );

    let swapped = replace_all(&doc, &query, &With::symbol(alt)).expect("replace");
    assert_eq!(swapped.report.replaced, 2);
    assert_eq!(swapped.report.skipped, 0);
    assert!(swapped.commands.iter().any(|command| matches!(
        command,
        Command::ReplaceSymbolTimeline { symbol, .. } if *symbol == outer
    )));
    let session = session_apply(doc, swapped.commands);
    let Content::Instance(instance) =
        session.document().scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("expected instance");
    };
    assert_eq!(instance.symbol(), alt);
    let Content::Instance(inside) = session
        .document()
        .symbol(outer)
        .expect("outer")
        .timeline()
        .layers()[0]
        .spans()[0]
        .content()
    else {
        panic!("expected instance");
    };
    assert_eq!(inside.symbol(), alt);
    assert_eq!(inside.playback().first_frame, 1);
}

#[test]
fn scene_span_replacement_keeps_tween_ease_mark_and_duration() {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, RED).expect("rect");
    let duration = NonZeroU32::new(3).expect("duration");
    let original = FrameSpan::new(4, duration, Content::Shape(shape))
        .with_tween(Tween::Linear)
        .with_ease(20)
        .with_mark(Some(GREEN));
    let doc = document(vec![scene("S", vec![layer("L", vec![original])])], vec![]);
    let query = Query::color(RED, Scope::Scene);
    let planned = replace_all(&doc, &query, &With::color(BLUE)).expect("replace");
    assert_eq!(planned.report.replaced, 1);
    assert!(
        planned
            .commands
            .iter()
            .any(|command| matches!(command, Command::RemoveSpan { start: 4, .. }))
    );
    let session = session_apply(doc, planned.commands);
    let replaced = &session.document().scenes()[0].timeline().layers()[0].spans()[0];
    assert_eq!(replaced.start(), 4);
    assert_eq!(replaced.duration(), duration);
    assert_eq!(replaced.tween(), Tween::Linear);
    assert_eq!(replaced.ease(), 20);
    assert_eq!(replaced.mark(), Some(GREEN));
    let Content::Shape(shape) = replaced.content() else {
        panic!("expected shape");
    };
    assert_eq!(shape.fill(), BLUE);
}

#[test]
fn missing_symbols_wrong_kinds_and_no_matches_are_errors() {
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape("hi", "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("zzz", TextOptions::default(), Scope::Scene).expect("query");
    assert_eq!(
        replace_all(&doc, &query, &With::text("x").expect("with")).expect_err("nothing matches"),
        FindError::NothingMatches
    );
    let query = Query::text("hi", TextOptions::default(), Scope::Scene).expect("query");
    assert_eq!(
        replace_all(&doc, &query, &With::color(BLUE)).expect_err("wrong kind"),
        FindError::WrongKind
    );
    let missing = SymbolId::new();
    assert_eq!(
        replace_all(
            &doc,
            &Query::symbol(missing, Scope::Scene),
            &With::symbol(missing)
        )
        .expect_err("missing symbol"),
        FindError::NoSuchSymbol(missing)
    );
}
