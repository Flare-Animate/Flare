//! Layer parenting: making a layer follow the symbol instance on another layer, as a hand
//! follows an arm. See `flare_document::LayerLink` for how the follower is drawn.

use flare_commands::{Command, LayerChange};
use flare_core::{LayerId, SceneId, Transform2D};
use flare_document::{Document, LayerLink};
use thiserror::Error;

use crate::common::scene_timeline;

/// Why a layer could not be made to follow another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LinkRefusal {
    #[error("there is no such layer")]
    NoSuchLayer,
    #[error("a layer cannot follow itself, or a layer that follows it")]
    Loop,
    #[error("a folder, mask, guide or camera layer cannot follow or be followed")]
    NotArt,
    #[error(
        "the layer to follow shows no symbol instance at frame {0}: convert its drawing to a symbol first"
    )]
    NoInstance(u32),
}

/// The commands that make `layer` follow `to` from `frame` on, or follow nothing with `None`.
/// Nothing moves when the link is made: the followed instance's pose at `frame` is kept as the
/// pose the follower was drawn against, and only later changes of it are passed on. Nothing to do
/// when it already follows `to`.
pub fn follow(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    to: Option<LayerId>,
    frame: u32,
) -> Result<Vec<Command>, LinkRefusal> {
    let timeline = scene_timeline(document, scene).ok_or(LinkRefusal::NoSuchLayer)?;
    let layers = timeline.layers();
    let follower = layers
        .iter()
        .find(|l| l.id() == layer)
        .ok_or(LinkRefusal::NoSuchLayer)?;
    let update = |link| {
        vec![Command::UpdateLayer {
            scene,
            layer,
            change: LayerChange::Link(link),
        }]
    };
    let Some(to) = to else {
        return Ok(if follower.link().is_some() {
            update(None)
        } else {
            Vec::new()
        });
    };
    if follower.link().is_some_and(|link| link.layer() == to) {
        return Ok(Vec::new());
    }
    let index = layers
        .iter()
        .position(|l| l.id() == to)
        .ok_or(LinkRefusal::NoSuchLayer)?;
    if timeline.link_loops(layer, to) {
        return Err(LinkRefusal::Loop);
    }
    let not_art =
        |l: &flare_document::Layer| l.is_folder() || l.is_mask() || l.is_guide() || l.is_camera();
    if not_art(follower) || not_art(&layers[index]) {
        return Err(LinkRefusal::NotArt);
    }
    let bind = flare_eval::followed_instance(layers, index, frame)
        .and_then(|matrix| Transform2D::new(matrix).ok())
        .filter(|bind| bind.as_affine().matrix2.determinant().abs() > 1e-12)
        .ok_or(LinkRefusal::NoInstance(frame))?;
    Ok(update(Some(LayerLink::new(to, bind))))
}

/// The layers `layer` may follow: every other layer that draws art and does not follow it.
pub fn candidates(document: &Document, scene: SceneId, layer: LayerId) -> Vec<LayerId> {
    let Some(timeline) = scene_timeline(document, scene) else {
        return Vec::new();
    };
    timeline
        .layers()
        .iter()
        .filter(|l| !(l.is_folder() || l.is_mask() || l.is_guide() || l.is_camera()))
        .map(flare_document::Layer::id)
        .filter(|&id| !timeline.link_loops(layer, id))
        .collect()
}

/// The layers that follow `layer`, directly.
pub fn followers(document: &Document, scene: SceneId, layer: LayerId) -> Vec<LayerId> {
    scene_timeline(document, scene).map_or_else(Vec::new, |timeline| {
        timeline
            .layers()
            .iter()
            .filter(|l| l.link().is_some_and(|link| link.layer() == layer))
            .map(flare_document::Layer::id)
            .collect()
    })
}

/// One line of the map of who follows whom: a layer, how deep it hangs under the layers it
/// follows (0 for one that follows nothing), and the layer it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkRow {
    pub layer: LayerId,
    pub depth: usize,
    pub parent: Option<LayerId>,
}

/// Every layer that may follow or be followed, as a tree: each layer that follows nothing in the
/// timeline's order, and under it the layers that follow it, deeper each time, each in the
/// timeline's order. A layer whose followed layer is gone or cannot be followed stands at the top.
/// Each layer is listed once, so a document that links in a loop still ends.
pub fn hierarchy(document: &Document, scene: SceneId) -> Vec<LinkRow> {
    let Some(timeline) = scene_timeline(document, scene) else {
        return Vec::new();
    };
    let art: Vec<&flare_document::Layer> = timeline
        .layers()
        .iter()
        .filter(|l| !(l.is_folder() || l.is_mask() || l.is_guide() || l.is_camera()))
        .collect();
    let parent_of = |layer: &flare_document::Layer| {
        layer
            .link()
            .map(|link| link.layer())
            .filter(|to| *to != layer.id() && art.iter().any(|l| l.id() == *to))
    };
    let mut out: Vec<LinkRow> = Vec::with_capacity(art.len());
    let mut stack: Vec<(LayerId, usize, Option<LayerId>)> = art
        .iter()
        .rev()
        .filter(|l| parent_of(l).is_none())
        .map(|l| (l.id(), 0, None))
        .collect();
    let walk = |stack: &mut Vec<(LayerId, usize, Option<LayerId>)>, out: &mut Vec<LinkRow>| {
        while let Some((layer, depth, parent)) = stack.pop() {
            if out.iter().any(|row| row.layer == layer) {
                continue;
            }
            out.push(LinkRow {
                layer,
                depth,
                parent,
            });
            stack.extend(
                art.iter()
                    .rev()
                    .filter(|l| parent_of(l) == Some(layer))
                    .map(|l| (l.id(), depth + 1, Some(layer))),
            );
        }
    };
    walk(&mut stack, &mut out);
    // Layers in a loop have no top to hang from: each starts a tree of its own.
    for layer in &art {
        if !out.iter().any(|row| row.layer == layer.id()) {
            stack.push((layer.id(), 0, parent_of(layer)));
            walk(&mut stack, &mut out);
        }
    }
    out
}

#[cfg(test)]
#[path = "layer_link_tests.rs"]
mod tests;
