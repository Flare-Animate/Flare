//! Layer depth (Animate's Layer Depth panel): a layer's depth behind the stage, its keys over
//! time and attachment to the camera. Each builder looks at the document and returns the commands
//! that make the change, or says why not, so a window, the command line and the MCP server
//! answer alike. The rules are in `docs/decisions/LAYER-DEPTH.md`.

use flare_core::{LayerId, SceneId};
use flare_document::{DepthKey, Document, Layer, MAX_DEPTH_KEYS, clamp_depth};

use super::{LayerRefusal, layer_in, update};
use crate::{Command, LayerChange};

/// A layer whose depth means nothing: the camera, folders, motion guides and masks (a mask takes
/// the depth of the layer it masks).
fn takes_depth(layer: &Layer) -> bool {
    !(layer.is_camera() || layer.is_folder() || layer.is_guide() || layer.is_mask())
}

fn checked(document: &Document, scene: SceneId, layer: LayerId) -> Result<&Layer, LayerRefusal> {
    let found = layer_in(document, scene, layer)?;
    if takes_depth(found) {
        Ok(found)
    } else {
        Err(LayerRefusal::Invalid(
            "a camera, folder, guide or mask layer has no depth",
        ))
    }
}

/// Sets the layer's own depth, in pixels behind the stage (negative: in front). Refused while the
/// layer has depth keys, since they decide the depth at each frame; use [`key_depth`] then.
pub fn set_depth(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    depth: f64,
) -> Result<Vec<Command>, LayerRefusal> {
    let found = checked(document, scene, layer)?;
    if !found.depth_keys().is_empty() {
        return Err(LayerRefusal::Invalid(
            "the layer has depth keys: key its depth at a frame, or clear the keys first",
        ));
    }
    Ok(update(scene, layer, LayerChange::Depth(clamp_depth(depth))))
}

/// Sets the layer's depth on `frame` as a key: the depth tweens linearly from one key to the next
/// and holds outside them. When the layer had no keys, its depth before is also keyed at frame 0
/// (unless the key is there), so the past does not change. Refused past [`MAX_DEPTH_KEYS`].
pub fn key_depth(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
    depth: f64,
) -> Result<Vec<Command>, LayerRefusal> {
    let found = checked(document, scene, layer)?;
    let mut keys: Vec<DepthKey> = found.depth_keys().to_vec();
    if keys.is_empty() && frame != 0 {
        keys.push(DepthKey::new(0, found.depth()));
    }
    match keys.binary_search_by_key(&frame, DepthKey::frame) {
        Ok(at) => keys[at] = DepthKey::new(frame, depth),
        Err(at) => {
            if keys.len() >= MAX_DEPTH_KEYS {
                return Err(LayerRefusal::Invalid("the layer has too many depth keys"));
            }
            keys.insert(at, DepthKey::new(frame, depth));
        }
    }
    Ok(update(scene, layer, LayerChange::DepthKeys(keys)))
}

/// Removes the depth key on `frame`. Refused when there is none there. When the last key goes,
/// the layer's depth becomes the value it had at that frame, so nothing jumps.
pub fn remove_depth_key(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Result<Vec<Command>, LayerRefusal> {
    let found = checked(document, scene, layer)?;
    let keys = found.depth_keys();
    if !keys.iter().any(|key| key.frame() == frame) {
        return Err(LayerRefusal::Invalid("there is no depth key on this frame"));
    }
    let left: Vec<DepthKey> = keys
        .iter()
        .copied()
        .filter(|key| key.frame() != frame)
        .collect();
    let mut commands = Vec::new();
    if left.is_empty() {
        commands.extend(update(
            scene,
            layer,
            LayerChange::Depth(found.depth_at(frame)),
        ));
    }
    commands.extend(update(scene, layer, LayerChange::DepthKeys(left)));
    Ok(commands)
}

/// Takes every depth key away, leaving the layer its depth at the playhead.
pub fn clear_depth_keys(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    frame: u32,
) -> Result<Vec<Command>, LayerRefusal> {
    let found = checked(document, scene, layer)?;
    if found.depth_keys().is_empty() {
        return Ok(Vec::new());
    }
    let mut commands = update(scene, layer, LayerChange::Depth(found.depth_at(frame)));
    commands.extend(update(scene, layer, LayerChange::DepthKeys(Vec::new())));
    Ok(commands)
}

/// Attaches the layer to the camera, or detaches it.
pub fn set_attached(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    attached: bool,
) -> Result<Vec<Command>, LayerRefusal> {
    let found = checked(document, scene, layer)?;
    if found.is_attached() == attached {
        return Ok(Vec::new());
    }
    Ok(update(scene, layer, LayerChange::Attached(attached)))
}
