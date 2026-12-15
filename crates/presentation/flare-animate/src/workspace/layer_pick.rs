//! Several layers picked at once in the timeline, as in Animate: Ctrl (Cmd) and a click on a
//! layer's name adds or takes it away, Shift and a click picks every layer from the active one to
//! it, and Delete Layer deletes them all in one step.

use flare_commands::layers;
use flare_core::LayerId;
use flare_document::Layer;

use super::*;

impl Workspace {
    /// A click on a layer's name, with the keys held: Ctrl (Cmd) adds or takes away, Shift picks
    /// the run to it, and a plain click picks it alone.
    pub(super) fn pick_layer(&mut self, layer: LayerId, modifiers: egui::Modifiers) {
        if modifiers.command {
            self.toggle_layer_pick(layer);
        } else if modifiers.shift {
            self.pick_layer_run(layer);
        } else {
            self.layers_picked.clear();
            self.select_layer(layer);
        }
    }

    /// Adds the layer to the picked ones (it becomes the active one), or takes it away.
    pub fn toggle_layer_pick(&mut self, layer: LayerId) {
        let picked = self.picked_layers();
        if picked.contains(&layer) && picked.len() > 1 {
            self.layers_picked.retain(|l| *l != layer);
            if self.active_layer_id() == Some(layer)
                && let Some(next) = self.layers_picked.pop()
            {
                self.select_layer(next);
            }
            return;
        }
        if let Some(active) = self.active_layer_id()
            && active != layer
            && !self.layers_picked.contains(&active)
        {
            self.layers_picked.push(active);
        }
        self.layers_picked.retain(|l| *l != layer);
        self.select_layer(layer);
    }

    /// Picks every layer from the active one to `layer`, in the timeline's order.
    pub fn pick_layer_run(&mut self, layer: LayerId) {
        let Some(scene) = self.document().scenes().first() else {
            return;
        };
        let order: Vec<LayerId> = scene.timeline().layers().iter().map(Layer::id).collect();
        let from = self
            .active_layer_id()
            .and_then(|a| order.iter().position(|l| *l == a));
        let to = order.iter().position(|l| *l == layer);
        let (Some(from), Some(to)) = (from, to) else {
            return self.select_layer(layer);
        };
        let (low, high) = (from.min(to), from.max(to));
        self.layers_picked = order[low..=high]
            .iter()
            .copied()
            .filter(|l| *l != layer)
            .collect();
        self.select_layer(layer);
    }

    /// The layers picked: the active one first, then the others still in the scene.
    pub fn picked_layers(&self) -> Vec<LayerId> {
        let mut out: Vec<LayerId> = self.active_layer_id().into_iter().collect();
        for layer in &self.layers_picked {
            if !out.contains(layer) && self.layer(*layer).is_some() {
                out.push(*layer);
            }
        }
        out
    }

    /// Whether the layer is one of those picked, so its row is lit.
    pub(super) fn is_layer_picked(&self, layer: LayerId) -> bool {
        self.active_layer_id() == Some(layer) || self.layers_picked.contains(&layer)
    }

    /// Deletes the picked layers in one step. One layer always stays.
    pub fn delete_picked_layers(&mut self) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let mut document = self.document().clone();
        let mut commands = Vec::new();
        for layer in self.picked_layers() {
            match layers::delete(&document, scene, layer) {
                Ok(more) => {
                    if let Ok(Some(next)) = flare_commands::apply_all(&document, more.clone()) {
                        document = next;
                    }
                    commands.extend(more);
                }
                Err(layers::LayerRefusal::NoSuchLayer) => {}
                Err(refusal) => {
                    self.report(refusal.to_string());
                    break;
                }
            }
        }
        if commands.is_empty() {
            return;
        }
        self.run_batch(commands, "delete the layers");
        self.validate_selection();
        self.layers_picked.clear();
        self.current_layer = None;
    }
}
