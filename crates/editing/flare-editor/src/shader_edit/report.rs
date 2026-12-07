//! What the command line and the MCP server say about a graph and about an edit batch, as JSON,
//! so both say it the same way.

use flare_core::{ShaderGraph, ShaderNode};
use serde_json::{Value, json};

use super::{Edited, NodeKind, ValueKind, inputs_of, kind_of};

fn word(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Float => "number",
        ValueKind::Color => "color",
    }
}

/// The kinds of node: what each is called, what its inputs take and what it gives.
pub fn catalog() -> Value {
    let ops: Vec<Value> = NodeKind::ALL
        .into_iter()
        .map(|kind| {
            json!({
                "op": kind.name(),
                "inputs": kind.inputs().iter().map(|k| word(*k)).collect::<Vec<_>>(),
                "gives": word(kind.output()),
            })
        })
        .collect();
    json!({ "ops": ops })
}

/// The graph as a list: each node's number, op, what it reads, what it gives and (for a constant
/// or a channel) its setting, and the number of the output.
pub fn describe(graph: &ShaderGraph) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let kind = kind_of(node);
            let mut entry = json!({
                "node": index,
                "op": kind.name(),
                "inputs": inputs_of(node),
                "gives": word(kind.output()),
            });
            match node {
                ShaderNode::Constant(value) => entry["value"] = json!(value),
                ShaderNode::Channel(_, channel) => entry["channel"] = json!(channel),
                _ => {}
            }
            entry
        })
        .collect();
    json!({ "nodes": nodes, "output": graph.output() })
}

/// What a batch made: the graph, and where the nodes it added landed.
pub fn edit_report(edited: &Edited) -> Value {
    let mut out = describe(&edited.graph);
    out["added"] = json!(edited.added);
    out["map"] = json!(edited.map);
    out["renumbered"] = json!(
        edited
            .map
            .iter()
            .enumerate()
            .filter(|(old, new)| new.is_some_and(|n| n != *old))
            .count()
    );
    out
}
