//! Depth keys (Layer Depth) follow the frames they sit on, as sound cues do: when frames are put
//! in or taken out, a key after them moves with them, and a key on a frame that is taken out goes.

use flare_commands::{Command, LayerChange};
use flare_core::SceneId;
use flare_document::{DepthKey, Layer};

/// Frames `count` long put in at `frame`: keys after `frame` move on by `count`.
pub(super) fn insert_keys(
    layer: &Layer,
    frame: u32,
    count: u32,
    scene: SceneId,
    mut commands: Vec<Command>,
) -> Option<Vec<Command>> {
    if !layer.depth_keys().iter().any(|k| k.frame() > frame) {
        return Some(commands);
    }
    let keys = layer
        .depth_keys()
        .iter()
        .map(|k| {
            if k.frame() > frame {
                Some(DepthKey::new(k.frame().checked_add(count)?, k.depth()))
            } else {
                Some(*k)
            }
        })
        .collect::<Option<Vec<_>>>()?;
    commands.push(keyed(scene, layer, keys));
    Some(commands)
}

/// Frames `from..=to` taken out: keys on them go, and keys after them move back by the number taken.
pub(super) fn remove_keys(
    layer: &Layer,
    from: u32,
    to: u32,
    scene: SceneId,
    mut commands: Vec<Command>,
) -> Option<Vec<Command>> {
    if !layer.depth_keys().iter().any(|k| k.frame() >= from) {
        return Some(commands);
    }
    let taken = to.checked_sub(from)?.checked_add(1)?;
    let keys = layer
        .depth_keys()
        .iter()
        .filter(|k| k.frame() < from || k.frame() > to)
        .map(|k| {
            if k.frame() > to {
                Some(DepthKey::new(k.frame().checked_sub(taken)?, k.depth()))
            } else {
                Some(*k)
            }
        })
        .collect::<Option<Vec<_>>>()?;
    if keys.as_slice() != layer.depth_keys() {
        commands.push(keyed(scene, layer, keys));
    }
    Some(commands)
}

fn keyed(scene: SceneId, layer: &Layer, keys: Vec<DepthKey>) -> Command {
    Command::UpdateLayer {
        scene,
        layer: layer.id(),
        change: LayerChange::DepthKeys(keys),
    }
}
