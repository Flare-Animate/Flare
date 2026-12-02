//! Model records: a mannequin model of the person's own. The length of the name (2 bytes, little
//! endian), the name as UTF-8, then the model in the form `flare_mannequin::CustomModel` stores.
//! A model that does not read back as one is a corrupt file.

use flare_document::{MAX_MODEL_NAME_CHARS, MAX_MODEL_PAYLOAD_BYTES, ModelAsset};
use flare_mannequin::CustomModel;

use crate::StorageError;

/// The most a model record is once decompressed: a name and a model.
pub(crate) const MAX_MODEL_RECORD_BYTES: usize =
    MAX_MODEL_PAYLOAD_BYTES + 2 + 4 * MAX_MODEL_NAME_CHARS;

pub(crate) fn frame(asset: &ModelAsset) -> Vec<u8> {
    let name = asset.name().as_bytes();
    let mut out = Vec::with_capacity(2 + name.len() + asset.payload().len());
    out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(asset.payload());
    out
}

pub(crate) fn unframe(raw: &[u8]) -> Result<ModelAsset, StorageError> {
    let corrupt = |why: &str| StorageError::Corrupt(format!("invalid model: {why}"));
    let (head, rest) = raw
        .split_at_checked(2)
        .ok_or_else(|| corrupt("cut short"))?;
    let len = usize::from(u16::from_le_bytes([head[0], head[1]]));
    let (name, payload) = rest
        .split_at_checked(len)
        .ok_or_else(|| corrupt("cut short"))?;
    let name = std::str::from_utf8(name).map_err(|_| corrupt("the name is not text"))?;
    CustomModel::from_bytes(payload).map_err(|e| corrupt(&e.to_string()))?;
    ModelAsset::new(name, payload.to_vec()).map_err(|e| corrupt(&e.to_string()))
}
