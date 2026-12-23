//! The movie as an outline: its scenes, the layers of each, the keyframes of each layer with what
//! each holds, and the library's symbols with how many instances use each. The Movie Explorer
//! panel, `flare info --tree` and the MCP `movie_outline` tool all read this one outline, so they
//! show the same tree.

mod json;
#[cfg(test)]
mod tests;

pub use json::outline_json;

use flare_core::{LayerId, SymbolId};
use flare_document::{Content, Document, SymbolKind, Timeline};

/// The whole movie as an outline.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outline {
    pub scenes: Vec<SceneNode>,
    pub symbols: Vec<SymbolNode>,
}

/// A scene, by its place in the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneNode {
    pub index: usize,
    pub name: String,
    pub layers: Vec<LayerNode>,
}

/// A layer of a scene or a symbol, top to bottom as the timeline shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerNode {
    pub id: LayerId,
    pub name: String,
    pub keyframes: Vec<KeyframeNode>,
}

/// A keyframe: where it starts, how long it holds, and what it holds, bottom element first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyframeNode {
    pub start: u32,
    pub duration: u32,
    pub elements: Vec<ElementNode>,
}

/// One element of a keyframe, bottom first: its place and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementNode {
    pub index: usize,
    pub kind: ElementKind,
}

/// What an element is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Shape,
    Instance(SymbolId),
    Bitmap,
    Camera,
    Armature,
    Empty,
}

/// A library symbol and how many instances use it, anywhere in the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolNode {
    pub id: SymbolId,
    pub name: String,
    pub kind: SymbolKind,
    pub uses: usize,
}

/// The outline of `document`.
pub fn outline(document: &Document) -> Outline {
    let scenes = document
        .scenes()
        .iter()
        .enumerate()
        .map(|(index, scene)| SceneNode {
            index,
            name: scene.name().to_owned(),
            layers: timeline_layers(scene.timeline()),
        })
        .collect();
    let symbols = document
        .symbols()
        .iter()
        .map(|symbol| {
            let uses = document
                .scenes()
                .iter()
                .map(|s| uses_in(s.timeline(), symbol.id()))
                .chain(
                    document
                        .symbols()
                        .iter()
                        .map(|other| uses_in(other.timeline(), symbol.id())),
                )
                .sum();
            SymbolNode {
                id: symbol.id(),
                name: symbol.name().to_owned(),
                kind: symbol.kind(),
                uses,
            }
        })
        .collect();
    Outline { scenes, symbols }
}

fn timeline_layers(timeline: &Timeline) -> Vec<LayerNode> {
    timeline
        .layers()
        .iter()
        .map(|layer| LayerNode {
            id: layer.id(),
            name: layer.name().to_owned(),
            keyframes: layer
                .spans()
                .iter()
                .map(|span| KeyframeNode {
                    start: span.start(),
                    duration: span.duration().get(),
                    elements: span
                        .elements()
                        .enumerate()
                        .map(|(index, content)| ElementNode {
                            index,
                            kind: kind_of(content),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

fn kind_of(content: &Content) -> ElementKind {
    match content {
        Content::Shape(_) => ElementKind::Shape,
        Content::Instance(instance) => ElementKind::Instance(instance.symbol()),
        Content::Bitmap(_) => ElementKind::Bitmap,
        Content::Camera(_) => ElementKind::Camera,
        Content::Armature(_) => ElementKind::Armature,
        Content::Empty => ElementKind::Empty,
    }
}

/// How many instances of `symbol` a timeline holds, counting every keyframe.
fn uses_in(timeline: &Timeline, symbol: SymbolId) -> usize {
    timeline
        .layers()
        .iter()
        .flat_map(|layer| layer.spans())
        .flat_map(|span| span.elements())
        .filter(|content| matches!(content, Content::Instance(i) if i.symbol() == symbol))
        .count()
}

impl Outline {
    /// The outline with only what matches `query` (case ignored) and the rows above it that lead
    /// to it: a scene, layer or keyframe stays when something under it matches, or its own name
    /// does. An empty query keeps everything.
    pub fn filtered(&self, query: &str) -> Outline {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return self.clone();
        }
        let hit = |text: &str| text.to_lowercase().contains(&query);
        let symbol_name = |id: SymbolId| {
            self.symbols
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.name.as_str())
                .unwrap_or("")
        };
        let element_hit = |e: &ElementNode| match e.kind {
            ElementKind::Instance(id) => hit(symbol_name(id)),
            _ => false,
        };
        let scenes = self
            .scenes
            .iter()
            .filter_map(|scene| {
                let layers: Vec<LayerNode> = scene
                    .layers
                    .iter()
                    .filter_map(|layer| {
                        let keys: Vec<KeyframeNode> = layer
                            .keyframes
                            .iter()
                            .filter(|key| key.elements.iter().any(element_hit))
                            .cloned()
                            .collect();
                        (hit(&layer.name) || !keys.is_empty()).then(|| LayerNode {
                            id: layer.id,
                            name: layer.name.clone(),
                            keyframes: if keys.is_empty() {
                                layer.keyframes.clone()
                            } else {
                                keys
                            },
                        })
                    })
                    .collect();
                (hit(&scene.name) || !layers.is_empty()).then(|| SceneNode {
                    index: scene.index,
                    name: scene.name.clone(),
                    layers,
                })
            })
            .collect();
        let symbols = self
            .symbols
            .iter()
            .filter(|s| hit(&s.name))
            .cloned()
            .collect();
        Outline { scenes, symbols }
    }
}
