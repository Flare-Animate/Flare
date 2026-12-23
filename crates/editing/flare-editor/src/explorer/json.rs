//! The outline as JSON, for `flare info --tree` and the MCP `movie_outline` tool, so both print the
//! same tree the desktop Movie Explorer draws.

use flare_document::{Document, SymbolKind};
use serde_json::{Value, json};

use super::{ElementKind, Outline, outline};

/// The outline of `document` as JSON.
pub fn outline_json(document: &Document) -> Value {
    tree_json(&outline(document))
}

fn tree_json(tree: &Outline) -> Value {
    let scenes: Vec<Value> = tree
        .scenes
        .iter()
        .map(|scene| {
            let layers: Vec<Value> = scene
                .layers
                .iter()
                .map(|layer| {
                    let keyframes: Vec<Value> = layer
                        .keyframes
                        .iter()
                        .map(|key| {
                            let elements: Vec<Value> = key
                                .elements
                                .iter()
                                .map(|element| match element.kind {
                                    ElementKind::Instance(symbol) => json!({
                                        "index": element.index, "kind": "instance",
                                        "symbol": symbol.as_uuid(),
                                    }),
                                    other => json!({ "index": element.index, "kind": kind_name(other) }),
                                })
                                .collect();
                            json!({ "start": key.start, "duration": key.duration, "elements": elements })
                        })
                        .collect();
                    json!({ "id": layer.id.as_uuid(), "name": layer.name, "keyframes": keyframes })
                })
                .collect();
            json!({ "index": scene.index, "name": scene.name, "layers": layers })
        })
        .collect();
    let symbols: Vec<Value> = tree
        .symbols
        .iter()
        .map(|symbol| {
            json!({
                "id": symbol.id.as_uuid(), "name": symbol.name,
                "kind": kind_of_symbol(symbol.kind), "uses": symbol.uses,
            })
        })
        .collect();
    json!({ "scenes": scenes, "symbols": symbols })
}

fn kind_name(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Shape => "shape",
        ElementKind::Instance(_) => "instance",
        ElementKind::Bitmap => "bitmap",
        ElementKind::Camera => "camera",
        ElementKind::Armature => "armature",
        ElementKind::Empty => "empty",
    }
}

fn kind_of_symbol(kind: SymbolKind) -> &'static str {
    kind.name()
}
