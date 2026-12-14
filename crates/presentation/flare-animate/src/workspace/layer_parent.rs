//! Layer parenting in the editor: which layer a layer follows, picked in the Properties panel's
//! Layer tab or the layer's menu in the timeline, and marked by a link in the timeline. The work
//! is `flare_tools::layer_link`'s.

use egui::Ui;
use flare_core::LayerId;
use flare_tools::layer_link::{self, LinkRefusal};
use flare_ui::chrome;

use super::Workspace;

impl Workspace {
    /// Makes `layer` follow the instance on `to` from the current frame on (nothing moves now),
    /// or follow nothing with `None`, as one undo step.
    pub fn set_layer_parent(&mut self, layer: LayerId, to: Option<LayerId>) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        match layer_link::follow(self.document(), scene, layer, to, self.frame) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => self.run_batch(commands, "change the layer's parent"),
            Err(refusal) => {
                let key = match refusal {
                    LinkRefusal::NoSuchLayer => "msg-parent-no-layer",
                    LinkRefusal::Loop => "msg-parent-loop",
                    LinkRefusal::NotArt => "msg-parent-not-art",
                    LinkRefusal::NoInstance(_) => "msg-parent-no-instance",
                };
                let message = self.tr(key);
                self.report(message);
            }
        }
    }

    /// The name of the layer `layer` follows, if any.
    pub(in crate::workspace) fn parent_name(&self, layer: LayerId) -> Option<String> {
        let link = self.layer(layer)?.link()?;
        self.layer(link.layer()).map(|l| l.name().to_owned())
    }

    /// The choices of a layer's parent: None, then every layer it may follow. Returns what was
    /// picked, `Some(None)` for none.
    fn parent_choices(&self, ui: &mut Ui, layer: LayerId) -> Option<Option<LayerId>> {
        let current = self.layer(layer).and_then(|l| l.link()).map(|l| l.layer());
        let mut picked = None;
        if ui
            .selectable_label(current.is_none(), tr!(self, "prop-layer-parent-none"))
            .clicked()
        {
            picked = Some(None);
        }
        let candidates = self
            .scene_id()
            .map(|scene| layer_link::candidates(self.document(), scene, layer))
            .unwrap_or_default();
        for id in candidates {
            let Some(name) = self.layer(id).map(|l| l.name().to_owned()) else {
                continue;
            };
            if ui.selectable_label(current == Some(id), name).clicked() {
                picked = Some(Some(id));
            }
        }
        picked
    }

    /// The Layer tab's Parent row: a list of the layers `layer` may follow.
    pub(in crate::workspace) fn parent_row(&mut self, ui: &mut Ui, layer: LayerId, draws: bool) {
        let shown = self
            .parent_name(layer)
            .unwrap_or_else(|| tr!(self, "prop-layer-parent-none"));
        let mut picked = None;
        chrome::row(ui, &tr!(self, "prop-layer-parent"), |ui| {
            ui.add_enabled_ui(draws, |ui| {
                egui::ComboBox::from_id_salt("parent of the layer")
                    .selected_text(shown)
                    .show_ui(ui, |ui| picked = self.parent_choices(ui, layer));
            });
        });
        if let Some(to) = picked {
            self.set_layer_parent(layer, to);
        }
        ui.weak(tr!(self, "prop-layer-parent-hint"));
    }

    /// The layer menu's "Parent layer" submenu.
    pub(in crate::workspace) fn parent_menu(&mut self, ui: &mut Ui, layer: LayerId) {
        let mut picked = None;
        ui.menu_button(tr!(self, "msg-layer-parent"), |ui| {
            picked = self.parent_choices(ui, layer);
            if picked.is_some() {
                ui.close();
            }
        });
        if let Some(to) = picked {
            self.set_layer_parent(layer, to);
            ui.close();
        }
    }
}
