//! The mannequin models a project holds, edited: the one place that decides how a model of the
//! person's own is read, stored, replaced or taken out, so the Mannequin panel, `flare mannequin`
//! and the MCP server do the same thing and every change is one undo step. A model is stored in
//! the form `flare_mannequin::CustomModel` writes; nothing is stored that does not read back.

use flare_commands::Command;
use flare_document::{Document, ModelAsset, ModelAssetError};
use flare_mannequin::{CustomModel, ModelError, checked_name};

/// Why a model could not be added, read or removed.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ModelLibraryError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Asset(#[from] ModelAssetError),
    #[error("mannequin model {0:?} is not in this project")]
    Missing(String),
}

/// What a stored model is, for a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSummary {
    pub name: String,
    pub vertices: usize,
    pub triangles: usize,
    pub bytes: usize,
}

/// The model called `name`, as the document has it.
pub fn find<'a>(document: &'a Document, name: &str) -> Option<&'a ModelAsset> {
    document
        .model_assets()
        .iter()
        .find(|asset| asset.name() == name.trim())
}

/// The model called `name`, read back from the project.
pub fn load(document: &Document, name: &str) -> Result<CustomModel, ModelLibraryError> {
    let asset =
        find(document, name).ok_or_else(|| ModelLibraryError::Missing(name.trim().to_owned()))?;
    Ok(CustomModel::from_bytes(asset.payload())?)
}

/// Each stored model, in the order the project holds them. A model that does not read back (which
/// a project cannot hold) is left out.
pub fn list(document: &Document) -> Vec<ModelSummary> {
    document
        .model_assets()
        .iter()
        .filter_map(|asset| {
            let model = CustomModel::from_bytes(asset.payload()).ok()?;
            Some(ModelSummary {
                name: asset.name().to_owned(),
                vertices: model.vertex_count(),
                triangles: model.triangle_count(),
                bytes: asset.payload().len(),
            })
        })
        .collect()
}

/// The command that reads the model file `bytes` (glTF, GLB or OBJ) and adds it as `name`, or
/// replaces the model of that name; with what was stored. The library's size is checked when the
/// command is applied.
pub fn import(
    document: &Document,
    name: &str,
    bytes: &[u8],
) -> Result<(Command, ModelSummary), ModelLibraryError> {
    let name = checked_name(name)?;
    let model = CustomModel::from_file(bytes)?;
    let asset = ModelAsset::new(name.clone(), model.to_bytes())?;
    let summary = ModelSummary {
        name,
        vertices: model.vertex_count(),
        triangles: model.triangle_count(),
        bytes: asset.payload().len(),
    };
    let mut assets = document.model_assets().to_vec();
    assets.retain(|existing| existing.name() != asset.name());
    assets.push(asset);
    Ok((Command::SetModelAssets(assets), summary))
}

/// The command that takes the model called `name` out of the project.
pub fn remove(document: &Document, name: &str) -> Result<Command, ModelLibraryError> {
    find(document, name).ok_or_else(|| ModelLibraryError::Missing(name.trim().to_owned()))?;
    let mut assets = document.model_assets().to_vec();
    assets.retain(|existing| existing.name() != name.trim());
    Ok(Command::SetModelAssets(assets))
}

#[cfg(test)]
#[path = "model_library_tests.rs"]
mod tests;
