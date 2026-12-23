#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{
    DocumentId, DocumentPoint, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId,
    Transform2D,
};
use flare_document::{
    Content, Document, FrameSpan, Gradient, GradientKind, GradientStop, Instance, Layer, PlayMode,
    Playback, Scene, Shape, Spread, Stroke, Symbol, TextSource, Timeline,
};
use flare_history::EditorSession;

use super::*;

mod replace;
mod replace_kinds;

pub(super) const RED: Rgba8 = Rgba8::opaque(0xFF, 0x00, 0x00);
pub(super) const BLUE: Rgba8 = Rgba8::opaque(0x00, 0x00, 0xFF);
pub(super) const GREEN: Rgba8 = Rgba8::opaque(0x00, 0xFF, 0x00);

pub(super) fn point(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("finite point")
}

pub(super) fn rate() -> FrameRate {
    FrameRate::new(24, 1).expect("rate")
}

pub(super) fn span(content: Content) -> FrameSpan {
    FrameSpan::new(0, NonZeroU32::MIN, content)
}

pub(super) fn layer(name: &str, spans: Vec<FrameSpan>) -> Layer {
    Layer::new(LayerId::new(), name, spans).expect("layer")
}

pub(super) fn text_source(text: &str, family: &str) -> TextSource {
    TextSource::new(text, family, 20.0, false, false, point(0.0, 0.0)).expect("text source")
}

pub(super) fn text_shape(text: &str, family: &str, fill: Rgba8) -> Shape {
    Shape::rect(ShapeId::new(), 0.0, 0.0, 10.0, 10.0, fill)
        .expect("rect")
        .with_text(text_source(text, family))
}

pub(super) fn instance(symbol: SymbolId) -> Instance {
    Instance::new(InstanceId::new(), symbol, Transform2D::IDENTITY)
}

pub(super) fn scene(name: &str, layers: Vec<Layer>) -> Scene {
    Scene::new(SceneId::new(), name, Timeline::new(layers))
}

pub(super) fn document(scenes: Vec<Scene>, symbols: Vec<Symbol>) -> Document {
    Document::new(DocumentId::new(), rate(), scenes, symbols).expect("document")
}

pub(super) fn fake_reshape(source: &TextSource, old: &Shape) -> Result<Shape, String> {
    Ok(Shape::rect(old.id(), 0.0, 0.0, 1.0, 1.0, old.fill())
        .ok_or_else(|| "rect".to_string())?
        .with_text(source.clone()))
}

pub(super) fn session_apply(document: Document, commands: Vec<Command>) -> EditorSession {
    let mut session = EditorSession::new(document);
    session.apply(commands).expect("apply");
    session
}

#[test]
fn queries_are_checked_and_keys_round_trip() {
    let opts = TextOptions::default();
    assert_eq!(
        Query::text("", opts, Scope::Scene).expect_err("empty"),
        FindError::EmptyQuery
    );
    let long = "a".repeat(MAX_QUERY_CHARS + 1);
    assert_eq!(
        Query::text(&long, opts, Scope::Scene).expect_err("long"),
        FindError::QueryTooLong
    );
    assert!(
        Query::text("(", opts, Scope::Scene).is_ok(),
        "plain text is literal"
    );
    let regex = TextOptions {
        regex: true,
        ..opts
    };
    assert!(matches!(
        Query::text("(", regex, Scope::Scene).expect_err("bad regex"),
        FindError::BadPattern(_)
    ));
    assert_eq!(
        Query::font("   ", Scope::Scene).expect_err("empty font"),
        FindError::BadFont
    );
    assert_eq!(
        With::text(&long).expect_err("long replacement"),
        FindError::ReplacementTooLong
    );
    assert_eq!(
        With::font(" ").expect_err("empty replacement font"),
        FindError::BadFont
    );
    for kind in Kind::ALL {
        assert_eq!(kind_from_key(kind.key()), Some(kind));
    }
    assert_eq!(kind_from_key("colour"), Some(Kind::Color));
    assert_eq!(kind_from_key("nope"), None);
    for field in Field::ALL {
        assert_eq!(field_from_key(field.key()), Some(field));
    }
    assert_eq!(field_from_key("nope"), None);
    for scope in [Scope::Scene, Scope::Document] {
        let key = match scope {
            Scope::Scene => "scene",
            Scope::Document => "document",
        };
        assert_eq!(scope_from_key(key), Some(scope));
    }
    assert_eq!(scope_from_key("all"), None);
    let query = Query::color(Rgba8::new(1, 2, 3, 4), Scope::Document);
    assert_eq!(query.kind(), Kind::Color);
    assert_eq!(query.scope(), Scope::Document);
    assert_eq!(With::color(RED).kind(), Kind::Color);
    assert_eq!(With::text("x").expect("text").kind(), Kind::Text);
    assert_eq!(With::font("Arial").expect("font").kind(), Kind::Font);
    assert_eq!(With::symbol(SymbolId::new()).kind(), Kind::Symbol);
}

#[test]
fn text_search_finds_layer_names_and_text_with_options() {
    let text = text_shape("Café CAFÉ cat scatter", "Arial", RED);
    let doc = document(
        vec![scene(
            "S",
            vec![
                layer("Text", vec![span(Content::Shape(text))]),
                layer("Layer Two", vec![]),
            ],
        )],
        vec![],
    );
    let opts = TextOptions::default();
    let query = Query::text("café", opts, Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert!(!hits.truncated);
    let found: Vec<(Field, usize, usize, &str)> = hits
        .hits
        .iter()
        .map(|hit| (hit.field, hit.start, hit.end, hit.found.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![(Field::Text, 0, 4, "Café"), (Field::Text, 5, 9, "CAFÉ")]
    );
    assert_eq!(hits.hits[0].context, "Café CAFÉ cat scatter");
    assert_eq!(hits.hits[0].layer_name(&doc), Some("Text"));

    let case = TextOptions {
        match_case: true,
        ..opts
    };
    let query = Query::text("Café", case, Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1);
    assert_eq!((hits.hits[0].start, hits.hits[0].end), (0, 4));

    let whole = TextOptions {
        whole_word: true,
        ..opts
    };
    let query = Query::text("cat", whole, Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1, "scatter is not a whole-word match");
    assert_eq!(hits.hits[0].found, "cat");

    let regex = TextOptions {
        regex: true,
        ..opts
    };
    let query = Query::text("(c.t)", regex, Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 2);
    assert_eq!(hits.hits[0].found, "cat");
    assert_eq!((hits.hits[1].start, hits.hits[1].end), (15, 18));

    let query = Query::text("layer", opts, Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1);
    assert_eq!(hits.hits[0].field, Field::LayerName);
    assert_eq!(hits.hits[0].layer_name(&doc), Some("Layer Two"));
    assert_eq!((hits.hits[0].frame, hits.hits[0].element), (None, None));
    assert_eq!((hits.hits[0].start, hits.hits[0].end), (0, 5));
    assert!(hits.hits[0].target().matches(&hits.hits[0]));
}

#[test]
fn context_clips_long_text_on_one_line() {
    let long = format!("{}needle{}", "a".repeat(40), "b\n".repeat(40));
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![span(Content::Shape(text_shape(&long, "Arial", RED)))],
            )],
        )],
        vec![],
    );
    let query = Query::text("needle", TextOptions::default(), Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1);
    let context = &hits.hits[0].context;
    assert!(context.starts_with('…'), "{context:?}");
    assert!(context.contains("needle"), "{context:?}");
    assert!(!context.contains('\n'));
    assert_eq!(hits.hits[0].found, "needle");
    assert_eq!((hits.hits[0].start, hits.hits[0].end), (40, 46));
}

#[test]
fn scope_limits_to_current_scene_and_reachable_symbols() {
    let inner = SymbolId::new();
    let outer = SymbolId::new();
    let loose = SymbolId::new();
    let symbols = vec![
        Symbol::new(
            inner,
            "Inner",
            Timeline::new(vec![layer(
                "Inner Layer",
                vec![span(Content::Shape(text_shape(
                    "needle inner",
                    "Arial",
                    RED,
                )))],
            )]),
        ),
        Symbol::new(
            outer,
            "Outer",
            Timeline::new(vec![layer(
                "Outer Layer",
                vec![span(Content::Instance(instance(inner)))],
            )]),
        ),
        Symbol::new(
            loose,
            "Loose",
            Timeline::new(vec![layer(
                "Loose Layer",
                vec![span(Content::Shape(text_shape(
                    "needle loose",
                    "Arial",
                    RED,
                )))],
            )]),
        ),
    ];
    let scenes = vec![
        scene(
            "One",
            vec![layer(
                "Scene Layer",
                vec![span(Content::Instance(instance(outer)))],
            )],
        ),
        scene(
            "Two",
            vec![layer(
                "Other",
                vec![span(Content::Shape(text_shape("needle two", "Arial", RED)))],
            )],
        ),
    ];
    let doc = document(scenes, symbols);
    let query = Query::text("needle", TextOptions::default(), Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    let wheres: Vec<Where> = hits.hits.iter().map(|hit| hit.at).collect();
    assert_eq!(
        wheres,
        vec![Where::Symbol(inner)],
        "only the symbols the scene uses whose text matches"
    );
    let query = Query::text("needle", TextOptions::default(), Scope::Document).expect("query");
    let hits = search(&doc, 0, &query);
    let wheres: Vec<Where> = hits.hits.iter().map(|hit| hit.at).collect();
    assert_eq!(
        wheres,
        vec![Where::Scene(1), Where::Symbol(inner), Where::Symbol(loose)]
    );
    assert!(
        search(
            &doc,
            99,
            &Query::text("needle", TextOptions::default(), Scope::Scene).expect("q")
        )
        .hits
        .is_empty()
    );
}

#[test]
fn font_search_matches_trimmed_case_insensitive_family() {
    let doc = document(
        vec![scene(
            "S",
            vec![
                layer(
                    "Text",
                    vec![span(Content::Shape(text_shape(
                        "hi",
                        "  Arial  ".trim(),
                        RED,
                    )))],
                ),
                layer(
                    "No text",
                    vec![span(Content::Shape(
                        Shape::rect(ShapeId::new(), 0.0, 0.0, 2.0, 2.0, BLUE).expect("rect"),
                    ))],
                ),
            ],
        )],
        vec![],
    );
    let query = Query::font("ARIAL", Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1);
    assert_eq!(hits.hits[0].field, Field::Font);
    assert_eq!(hits.hits[0].found, "Arial");
    assert_eq!((hits.hits[0].start, hits.hits[0].end), (0, 0));
    let query = Query::font("Times", Scope::Scene).expect("query");
    assert!(search(&doc, 0, &query).hits.is_empty());
}

#[test]
fn color_search_finds_fills_gradients_and_strokes_ignoring_alpha() {
    let gradient = Gradient::new(
        GradientKind::Linear,
        point(0.0, 0.0),
        point(10.0, 0.0),
        Spread::Pad,
        &[
            GradientStop::new(0.0, Rgba8::new(255, 0, 0, 40)).expect("stop"),
            GradientStop::new(1.0, GREEN).expect("stop"),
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
    .with_stroke(Stroke::new(2.0, Rgba8::new(255, 0, 0, 90)).expect("stroke"));
    let painted = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, BLUE)
        .expect("rect")
        .with_gradient(gradient)
        .with_stroke(Stroke::new(2.0, BLUE).expect("stroke"));
    let doc = document(
        vec![scene(
            "S",
            vec![layer(
                "L",
                vec![
                    span(Content::Shape(solid)),
                    FrameSpan::new(1, NonZeroU32::MIN, Content::Shape(painted)),
                ],
            )],
        )],
        vec![],
    );
    let query = Query::color(Rgba8::new(255, 0, 0, 7), Scope::Scene);
    let hits = search(&doc, 0, &query);
    let found: Vec<(Option<u32>, Option<usize>, Field, &str)> = hits
        .hits
        .iter()
        .map(|hit| (hit.frame, hit.element, hit.field, hit.found.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            (Some(0), Some(0), Field::Fill, "#ff0000"),
            (Some(0), Some(0), Field::Stroke, "#ff0000"),
            (Some(1), Some(0), Field::Fill, "#ff0000"),
        ]
    );
    let query = Query::color(BLUE, Scope::Scene);
    let hits = search(&doc, 0, &query);
    let found: Vec<(Option<u32>, Option<usize>, Field)> = hits
        .hits
        .iter()
        .map(|hit| (hit.frame, hit.element, hit.field))
        .collect();
    assert_eq!(found, vec![(Some(1), Some(0), Field::Stroke)]);
}

#[test]
fn symbol_search_finds_instances_by_symbol_id() {
    let target = SymbolId::new();
    let other = SymbolId::new();
    let mut placed = instance(target);
    placed = placed.with_playback(Playback {
        mode: PlayMode::PlayOnce,
        first_frame: 2,
    });
    let doc = document(
        vec![scene(
            "S",
            vec![layer("Instances", vec![span(Content::Instance(placed))])],
        )],
        vec![
            Symbol::new(target, "Button", Timeline::default()),
            Symbol::new(other, "Other", Timeline::default()),
        ],
    );
    let query = Query::symbol(target, Scope::Scene);
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 1);
    assert_eq!(hits.hits[0].field, Field::Instance);
    assert_eq!(hits.hits[0].found, "Button");
    assert_eq!(
        (hits.hits[0].frame, hits.hits[0].element),
        (Some(0), Some(0))
    );
    assert!(
        search(&doc, 0, &Query::symbol(other, Scope::Scene))
            .hits
            .is_empty()
    );
}

#[test]
fn hits_are_grouped_by_timeline_and_ordered_within_it() {
    let doc = document(
        vec![scene(
            "S",
            vec![
                layer(
                    "L1",
                    vec![span(Content::Shape(text_shape("x x", "Arial", RED)))],
                ),
                layer(
                    "L2",
                    vec![span(Content::Shape(text_shape("x", "Arial", RED)))],
                ),
            ],
        )],
        vec![],
    );
    let query = Query::text("x", TextOptions::default(), Scope::Scene).expect("query");
    let hits = search(&doc, 0, &query);
    assert_eq!(hits.hits.len(), 3);
    assert_eq!(hits.hits[0].field, Field::Text);
    assert_eq!(hits.hits[2].field, Field::Text);
    assert_ne!(hits.hits[0].layer, hits.hits[2].layer);
    let first = hits.hits[0].target();
    assert!(first.matches(&hits.hits[0]));
    assert!(!first.matches(&hits.hits[1]));
    assert!(timeline_of(&doc, Where::Scene(0)).is_some());
    assert!(timeline_of(&doc, Where::Scene(1)).is_none());
}
