//! The document's named shader graphs, edited: the one place that decides how a graph is added,
//! replaced or taken out, so the Shaders panel, `flare shader` and the MCP server do the same
//! thing and every change is one undo step.

use flare_commands::Command;
use flare_core::ShaderGraph;
use flare_document::{Document, ShaderAsset, ShaderAssetError};

use crate::shader_edit::{self, Edited, ShaderEdit, ShaderEditError};

/// Why a graph could not be added or removed.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ShaderLibraryError {
    #[error(transparent)]
    Asset(#[from] ShaderAssetError),
    #[error("shader graph {0:?} is not in this project")]
    Missing(String),
    #[error("shader graph {0:?} is already in this project")]
    Taken(String),
    #[error(transparent)]
    Edit(#[from] ShaderEditError),
    #[error(transparent)]
    Graph(#[from] flare_core::ShaderGraphError),
}

/// The graph called `name`, as the document has it.
pub fn find<'a>(document: &'a Document, name: &str) -> Option<&'a ShaderAsset> {
    document
        .shader_assets()
        .iter()
        .find(|asset| asset.name() == name.trim())
}

/// The command that adds `graph` as `name`, or replaces the graph of that name (a name is
/// matched after trimming). The library's size is checked when the command is applied.
pub fn set_graph(
    document: &Document,
    name: &str,
    graph: ShaderGraph,
) -> Result<Command, ShaderLibraryError> {
    let asset = ShaderAsset::new(name, graph)?;
    let mut assets = document.shader_assets().to_vec();
    assets.retain(|existing| existing.name() != asset.name());
    assets.push(asset);
    Ok(Command::SetShaderAssets(assets))
}

/// The command that adds a new graph called `name`, the picture passed through unchanged, to
/// start editing from. A name the library has is refused.
pub fn create_graph(document: &Document, name: &str) -> Result<Command, ShaderLibraryError> {
    if find(document, name).is_some() {
        return Err(ShaderLibraryError::Taken(name.trim().to_owned()));
    }
    set_graph(document, name, shader_edit::starter()?)
}

/// The command that makes `edits` (all or none) to the graph called `name`, with what they made.
/// One command, so one undo step however many edits there are.
pub fn edit_graph(
    document: &Document,
    name: &str,
    edits: &[ShaderEdit],
) -> Result<(Command, Edited), ShaderLibraryError> {
    let asset =
        find(document, name).ok_or_else(|| ShaderLibraryError::Missing(name.trim().to_owned()))?;
    let edited = shader_edit::apply(asset.graph(), edits)?;
    let command = set_graph(document, name, edited.graph.clone())?;
    Ok((command, edited))
}

/// The command that takes the graph called `name` out of the library.
pub fn remove_graph(document: &Document, name: &str) -> Result<Command, ShaderLibraryError> {
    find(document, name).ok_or_else(|| ShaderLibraryError::Missing(name.to_owned()))?;
    let mut assets = document.shader_assets().to_vec();
    assets.retain(|existing| existing.name() != name.trim());
    Ok(Command::SetShaderAssets(assets))
}

#[cfg(test)]
#[path = "shader_library_tests.rs"]
mod tests;
