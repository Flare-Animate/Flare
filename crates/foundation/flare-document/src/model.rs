//! A model of the person's own for the mannequin, kept in the project: a name and the model in
//! the stored form `flare-mannequin` reads and writes. The document checks only what it can
//! without reading the model (the name and the size); `flare_editor::model_library` parses it,
//! which is where a model is made, so a model in a document is always one that read back.

/// The most models a project holds.
pub const MAX_MODEL_ASSETS: usize = 8;
/// The longest model name, in characters.
pub const MAX_MODEL_NAME_CHARS: usize = 128;
/// The largest stored model, in bytes: above what `flare_mannequin::MAX_STORED_BYTES` allows.
pub const MAX_MODEL_PAYLOAD_BYTES: usize = 2_621_440;

/// Why a model could not be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ModelAssetError {
    #[error("a model's name must contain 1 to {MAX_MODEL_NAME_CHARS} characters")]
    BadName,
    #[error("a stored model is at most {MAX_MODEL_PAYLOAD_BYTES} bytes")]
    TooLarge,
    #[error("a model cannot be empty")]
    Empty,
}

/// A named model for the mannequin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelAsset {
    name: String,
    payload: Vec<u8>,
}

impl ModelAsset {
    pub fn new(name: impl Into<String>, payload: Vec<u8>) -> Result<Self, ModelAssetError> {
        let name = name.into();
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_MODEL_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(ModelAssetError::BadName);
        }
        if payload.is_empty() {
            return Err(ModelAssetError::Empty);
        }
        if payload.len() > MAX_MODEL_PAYLOAD_BYTES {
            return Err(ModelAssetError::TooLarge);
        }
        Ok(Self {
            name: name.to_owned(),
            payload,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The model, in the stored form `flare_mannequin::CustomModel::from_bytes` reads.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}
