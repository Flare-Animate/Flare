//! Searching a document for a checked query, and the hits it returns.

use std::collections::{HashMap, HashSet};

use flare_core::{LayerId, SymbolId};
use flare_document::{Content, Document, Scene, Shape, Symbol, Timeline};

use super::query::{CONTEXT, Field, Needle, Query, Scope, Where, clip, context, hex, rgb8};

/// Most hits one search keeps.
pub const MAX_HITS: usize = 100_000;

/// One place a search found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub at: Where,
    pub layer: LayerId,
    /// The keyframe's first frame; `None` for a layer's name.
    pub frame: Option<u32>,
    /// The element's index in its keyframe; `None` for a layer's name.
    pub element: Option<usize>,
    pub field: Field,
    /// A text match's characters in the field (`start..end`); `0..0` otherwise.
    pub start: usize,
    pub end: usize,
    /// What was found: the matched text, the font, the colour (`#rrggbb`), or the symbol's
    /// name.
    pub found: String,
    /// The text around a match, on one line; empty for other kinds.
    pub context: String,
}

impl Hit {
    /// What it takes to name this hit for a single replacement.
    pub fn target(&self) -> Target {
        Target {
            at: self.at,
            layer: self.layer,
            frame: self.frame,
            element: self.element,
            field: self.field,
            start: self.start,
        }
    }

    /// The name of the layer the hit is on, if the document still has it.
    pub fn layer_name<'a>(&self, document: &'a Document) -> Option<&'a str> {
        let timeline = timeline_of(document, self.at)?;
        timeline
            .layers()
            .iter()
            .find(|layer| layer.id() == self.layer)
            .map(|layer| layer.name())
    }
}

/// A hit's place, as a single replacement names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub at: Where,
    pub layer: LayerId,
    pub frame: Option<u32>,
    pub element: Option<usize>,
    pub field: Field,
    pub start: usize,
}

impl Target {
    /// Whether `hit` is the place this target names.
    pub fn matches(&self, hit: &Hit) -> bool {
        self.at == hit.at
            && self.layer == hit.layer
            && self.frame == hit.frame
            && self.element == hit.element
            && self.field == hit.field
            && self.start == hit.start
    }
}

/// What a search found, and whether it stopped at [`MAX_HITS`].
#[derive(Clone, Debug, Default)]
pub struct Hits {
    pub hits: Vec<Hit>,
    pub truncated: bool,
}

/// The timeline `at` names.
pub fn timeline_of(document: &Document, at: Where) -> Option<&Timeline> {
    match at {
        Where::Scene(index) => document.scenes().get(index).map(Scene::timeline),
        Where::Symbol(id) => document.symbol(id).map(Symbol::timeline),
    }
}

/// Every symbol reachable from `roots` through instances (the roots included), however deep.
fn reachable(document: &Document, roots: impl IntoIterator<Item = SymbolId>) -> HashSet<SymbolId> {
    let by_id: HashMap<SymbolId, &Symbol> = document
        .symbols()
        .iter()
        .map(|symbol| (symbol.id(), symbol))
        .collect();
    let mut seen = HashSet::new();
    let mut todo: Vec<SymbolId> = roots.into_iter().collect();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(symbol) = by_id.get(&id) {
            for used in symbol.timeline().referenced_symbols() {
                if !seen.contains(&used) {
                    todo.push(used);
                }
            }
        }
    }
    seen
}

/// The timelines a scope covers, in order: scenes first, then symbols in library order.
fn timelines(document: &Document, scene: usize, scope: Scope) -> Vec<Where> {
    match scope {
        Scope::Document => (0..document.scenes().len())
            .map(Where::Scene)
            .chain(
                document
                    .symbols()
                    .iter()
                    .map(|symbol| Where::Symbol(symbol.id())),
            )
            .collect(),
        Scope::Scene => {
            let Some(active) = document.scenes().get(scene) else {
                return Vec::new();
            };
            let inside = reachable(document, active.timeline().referenced_symbols());
            let mut out = vec![Where::Scene(scene)];
            for symbol in document.symbols() {
                if inside.contains(&symbol.id()) {
                    out.push(Where::Symbol(symbol.id()));
                }
            }
            out
        }
    }
}

fn font_key(family: &str) -> String {
    family.trim().to_lowercase()
}

fn fill_matches(shape: &Shape, rgb: [u8; 3]) -> bool {
    if let Some(gradient) = shape.gradient() {
        gradient
            .stops()
            .iter()
            .any(|stop| rgb8(stop.color()) == rgb)
    } else if shape.bitmap_fill().is_some() {
        false
    } else {
        rgb8(shape.fill()) == rgb
    }
}

fn stroke_matches(shape: &Shape, rgb: [u8; 3]) -> bool {
    shape
        .stroke()
        .is_some_and(|stroke| rgb8(stroke.color()) == rgb)
}

/// Collects hits as they are found, up to [`MAX_HITS`].
struct Found<'a> {
    document: &'a Document,
    query: &'a Query,
    hits: Vec<Hit>,
    truncated: bool,
}

impl Found<'_> {
    fn full(&mut self) -> bool {
        if self.hits.len() >= MAX_HITS {
            self.truncated = true;
        }
        self.truncated
    }

    fn push(&mut self, hit: Hit) {
        if !self.full() {
            self.hits.push(hit);
        }
    }

    fn text(
        &mut self,
        at: Where,
        layer: LayerId,
        frame: Option<u32>,
        element: Option<usize>,
        field: Field,
        text: &str,
    ) {
        let query = self.query;
        let Needle::Text { re, .. } = &query.needle else {
            return;
        };
        let (mut seen, mut ch) = (0usize, 0usize);
        for matched in re.find_iter(text) {
            if matched.is_empty() {
                continue;
            }
            ch += text
                .get(seen..matched.start())
                .map_or(0, |between| between.chars().count());
            let start = ch;
            let length = matched.as_str().chars().count();
            ch += length;
            seen = matched.end();
            if self.full() {
                return;
            }
            self.hits.push(Hit {
                at,
                layer,
                frame,
                element,
                field,
                start,
                end: start + length,
                found: clip(matched.as_str(), 4 * CONTEXT),
                context: context(text, matched.start(), matched.end()),
            });
        }
    }

    fn timeline(&mut self, at: Where, timeline: &Timeline) {
        let query = self.query;
        for layer in timeline.layers() {
            if self.full() {
                return;
            }
            if matches!(query.needle, Needle::Text { .. }) {
                self.text(at, layer.id(), None, None, Field::LayerName, layer.name());
            }
            for span in layer.spans() {
                if self.full() {
                    return;
                }
                let frame = Some(span.start());
                for (index, element) in span.elements().enumerate() {
                    if self.full() {
                        return;
                    }
                    match (&query.needle, element) {
                        (Needle::Text { .. }, Content::Shape(shape)) => {
                            if let Some(source) = shape.text() {
                                self.text(
                                    at,
                                    layer.id(),
                                    frame,
                                    Some(index),
                                    Field::Text,
                                    source.text(),
                                );
                            }
                        }
                        (Needle::Font(font), Content::Shape(shape)) => {
                            if let Some(source) = shape.text()
                                && font_key(source.family()) == *font
                            {
                                self.push(Hit {
                                    at,
                                    layer: layer.id(),
                                    frame,
                                    element: Some(index),
                                    field: Field::Font,
                                    start: 0,
                                    end: 0,
                                    found: source.family().to_owned(),
                                    context: String::new(),
                                });
                            }
                        }
                        (Needle::Color(color), Content::Shape(shape)) => {
                            if fill_matches(shape, *color) {
                                self.push(Hit {
                                    at,
                                    layer: layer.id(),
                                    frame,
                                    element: Some(index),
                                    field: Field::Fill,
                                    start: 0,
                                    end: 0,
                                    found: hex(*color),
                                    context: String::new(),
                                });
                            }
                            if stroke_matches(shape, *color) {
                                self.push(Hit {
                                    at,
                                    layer: layer.id(),
                                    frame,
                                    element: Some(index),
                                    field: Field::Stroke,
                                    start: 0,
                                    end: 0,
                                    found: hex(*color),
                                    context: String::new(),
                                });
                            }
                        }
                        (Needle::Symbol(id), Content::Instance(instance))
                            if instance.symbol() == *id =>
                        {
                            let found = self
                                .document
                                .symbol(*id)
                                .map(|symbol| symbol.name().to_owned())
                                .unwrap_or_default();
                            self.push(Hit {
                                at,
                                layer: layer.id(),
                                frame,
                                element: Some(index),
                                field: Field::Instance,
                                start: 0,
                                end: 0,
                                found,
                                context: String::new(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Every hit of `query` in its scope (from scene `scene`), in order, and whether the list
/// stopped at [`MAX_HITS`].
pub fn search(document: &Document, scene: usize, query: &Query) -> Hits {
    let mut found = Found {
        document,
        query,
        hits: Vec::new(),
        truncated: false,
    };
    for at in timelines(document, scene, query.scope) {
        if let Some(timeline) = timeline_of(document, at) {
            found.timeline(at, timeline);
        }
        if found.truncated {
            break;
        }
    }
    Hits {
        hits: found.hits,
        truncated: found.truncated,
    }
}
