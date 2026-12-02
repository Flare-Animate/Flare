//! Read and update the project's portable shader graph library.

use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::apply;
use crate::params_shader::{
    CreateShaderGraph, EditShaderGraph, GetShaderGraph, RemoveShaderGraph, SetShaderGraph,
};
use crate::server::{FlareServer, Outcome};

/// The most edits one call makes, so a list cannot run without end.
const MAX_EDITS: usize = 1024;

#[tool_router(router = shader_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(description = "Return a named shader graph in Flare's version 1 portable JSON format.")]
    fn get_shader_graph(&self, Parameters(a): Parameters<GetShaderGraph>) -> Outcome {
        self.read(|state| {
            let asset = state
                .session
                .document()
                .shader_assets()
                .iter()
                .find(|asset| asset.name() == a.name)
                .ok_or_else(|| format!("shader graph {:?} is not in this project", a.name))?;
            let bytes = flare_import::export_shader_graph(asset.graph())
                .map_err(|error| error.to_string())?;
            let graph_json = String::from_utf8(bytes).map_err(|error| error.to_string())?;
            Ok(json!({"name": asset.name(), "graph_json": graph_json}))
        })
    }

    #[tool(
        description = "List the kinds of shader node (op names, what each input takes, what the node gives) that `edit_shader_graph` adds."
    )]
    fn list_shader_ops(&self) -> Outcome {
        self.read(|_| Ok(flare_editor::shader_edit::catalog()))
    }

    #[tool(
        description = "Describe a saved shader graph as a node list: each node's number, op, the nodes it reads, what it gives, a constant's value or a channel's channel, and the output node."
    )]
    fn describe_shader_graph(&self, Parameters(a): Parameters<GetShaderGraph>) -> Outcome {
        self.read(|state| {
            let asset = flare_editor::shader_library::find(state.session.document(), &a.name)
                .ok_or_else(|| format!("shader graph {:?} is not in this project", a.name))?;
            let mut out = flare_editor::shader_edit::describe(asset.graph());
            out["name"] = json!(asset.name());
            Ok(out)
        })
    }

    #[tool(
        description = "Add a new shader graph to start from (the picture passed through unchanged); edit it with `edit_shader_graph`. A name the project has is refused. One undo step (needs write access)."
    )]
    fn create_shader_graph(&self, Parameters(a): Parameters<CreateShaderGraph>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let command =
                flare_editor::shader_library::create_graph(state.session.document(), &a.name)
                    .map_err(|error| error.to_string())?;
            let mut out = apply(state, vec![command])?;
            let asset = flare_editor::shader_library::find(state.session.document(), &a.name)
                .ok_or("the graph was not stored")?;
            let described = flare_editor::shader_edit::describe(asset.graph());
            out["nodes"] = described["nodes"].clone();
            out["output"] = described["output"].clone();
            out["created"] = json!(a.name.trim());
            Ok(out)
        })
    }

    #[tool(
        description = "Edit a saved shader graph's nodes: add a node, set a constant or a channel, connect an input to another node (a later node may feed an earlier one: the graph is put in order again), take a node out, choose the output or prune what does not lead to it. The whole batch is checked (no loops, a number where a number goes and a color where a color goes, at most 256 nodes, finite numbers) and applies as one undo step or not at all; the reply is the new node list with where the added nodes landed. See the `edits` field for the forms."
    )]
    fn edit_shader_graph(&self, Parameters(a): Parameters<EditShaderGraph>) -> Outcome {
        self.write(a.expected_revision, |state| {
            if a.edits.len() > MAX_EDITS {
                return Err(format!("at most {MAX_EDITS} edits at once"));
            }
            let edits = a
                .edits
                .into_iter()
                .enumerate()
                .map(|(i, value)| {
                    serde_json::from_value::<flare_editor::shader_edit::ShaderEdit>(value)
                        .map_err(|error| format!("edit {i} is not a shader edit: {error}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            if edits.is_empty() {
                return Err("give at least one edit".to_owned());
            }
            let (command, edited) =
                flare_editor::shader_library::edit_graph(state.session.document(), &a.name, &edits)
                    .map_err(|error| error.to_string())?;
            let mut out = apply(state, vec![command])?;
            let report = flare_editor::shader_edit::edit_report(&edited);
            if let (Some(into), Some(from)) = (out.as_object_mut(), report.as_object()) {
                into.extend(from.clone());
            }
            out["name"] = json!(a.name.trim());
            Ok(out)
        })
    }

    #[tool(description = "Take a named shader graph asset out of the open project. One undo step.")]
    fn remove_shader_graph(&self, Parameters(a): Parameters<RemoveShaderGraph>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let command =
                flare_editor::shader_library::remove_graph(state.session.document(), &a.name)
                    .map_err(|error| error.to_string())?;
            apply(state, vec![command])
        })
    }

    #[tool(description = "List the named shader graph assets saved in the open project.")]
    fn list_shader_graphs(&self) -> Outcome {
        self.read(|state| {
            Ok(json!({
                "shader_graphs": state.session.document().shader_assets().iter().map(|asset| {
                    json!({"name": asset.name(), "nodes": asset.graph().nodes().len()})
                }).collect::<Vec<_>>()
            }))
        })
    }

    #[tool(
        description = "Add or replace a named portable Flare shader graph asset using version 1 JSON. Graph nodes and limits are validated before the project changes. One undo step."
    )]
    fn set_shader_graph(&self, Parameters(a): Parameters<SetShaderGraph>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let graph = flare_import::import_shader_graph(a.graph_json.as_bytes())
                .map_err(|error| error.to_string())?;
            let command =
                flare_editor::shader_library::set_graph(state.session.document(), &a.name, graph)
                    .map_err(|error| error.to_string())?;
            apply(state, vec![command])
        })
    }
}
