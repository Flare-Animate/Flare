//! The color each layer is marked with in the timeline (and drawn in by outline mode).

use super::Workspace;
use flare_commands::{Command, LayerChange};
use flare_core::LayerId;
use flare_document::OUTLINE_PALETTE;

impl Workspace {
    /// Gives the layer the next color of the palette: one undo step.
    pub fn cycle_layer_outline(&mut self, layer: LayerId) {
        let Some(scene) = self.scene_id() else { return };
        let Some(next) = self
            .document()
            .scenes()
            .first()
            .and_then(|s| {
                s.timeline()
                    .layers()
                    .iter()
                    .enumerate()
                    .find(|(_, l)| l.id() == layer)
            })
            .map(|(index, l)| {
                let current = l.outline_or_default(index);
                let at = OUTLINE_PALETTE.iter().position(|c| *c == current);
                OUTLINE_PALETTE[at.map_or(0, |i| i + 1) % OUTLINE_PALETTE.len()]
            })
        else {
            return;
        };
        self.run_batch(
            vec![Command::UpdateLayer {
                scene,
                layer,
                change: LayerChange::Outline(Some(next)),
            }],
            "change the outline color",
        );
    }
}

impl Workspace {
    /// Shows the layer as outlines in its color, or as it is again: a click on its color
    /// square, as in Animate. It is a way of looking, so it is not an undo step.
    pub fn toggle_layer_outlined(&mut self, layer: LayerId) {
        if !self.display.outlined_layers.remove(&layer) {
            self.display.outlined_layers.insert(layer);
        }
    }

    /// Whether the layer shows as outlines.
    pub fn is_layer_outlined(&self, layer: LayerId) -> bool {
        self.display.outlined_layers.contains(&layer)
    }

    /// The scene layers shown as outlines, counted from 1 as the stage picture counts them.
    pub(super) fn outlined_sheets(&self) -> Vec<u32> {
        if self.display.outlined_layers.is_empty() {
            return Vec::new();
        }
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        self.document()
            .scenes()
            .iter()
            .find(|s| s.id() == scene)
            .map(|s| {
                s.timeline()
                    .layers()
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| self.display.outlined_layers.contains(&l.id()))
                    .filter_map(|(index, _)| u32::try_from(index + 1).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How the stage is drawn apart from what is in the document: Outline Mode and the layers
    /// shown as outlines. A change of it draws the picture again.
    pub(super) fn stage_look(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.display.outline_mode.hash(&mut hasher);
        self.outlined_sheets().hash(&mut hasher);
        hasher.finish()
    }
}
