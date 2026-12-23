use super::*;

pub(super) fn replace_all(
    doc: &Document,
    query: &Query,
    with: &With,
) -> Result<Replacement, FindError> {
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
