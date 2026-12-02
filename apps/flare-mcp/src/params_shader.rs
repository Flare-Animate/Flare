//! Parameters for shader graph library tools.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetShaderGraph {
    /// The asset's name; an asset with that name is replaced.
    pub name: String,
    /// Version 1 Flare shader graph JSON.
    pub graph_json: String,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateShaderGraph {
    /// The new graph's name; a name the project has is refused.
    pub name: String,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditShaderGraph {
    /// Name of the saved graph to edit.
    pub name: String,
    /// The edits, in order, all or none (at most 1024); each an object with an `edit` field:
    /// {"edit":"add_node","op":"sin","inputs":[6],"value":0.5,"channel":2} (`inputs`, `value`
    /// and `channel` optional; an input not given reads a new constant 0 or the source color),
    /// {"edit":"set_value","node":0,"value":0.5}, {"edit":"set_channel","node":1,"channel":2},
    /// {"edit":"connect","node":5,"slot":0,"source":7}, {"edit":"remove_node","node":3},
    /// {"edit":"set_output","node":5} or {"edit":"prune"}. Nodes are the numbers `describe_shader_graph`
    /// gives, and a node a batch adds is the next number (the constants made for its inputs
    /// first).
    pub edits: Vec<serde_json::Value>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetShaderGraph {
    /// Name of the saved graph.
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveShaderGraph {
    /// Name of the saved graph to take out.
    pub name: String,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
