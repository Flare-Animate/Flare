//! The Movie Explorer panel: the movie as a tree of scenes, layers and keyframes with what each
//! holds, and the library's symbols with their uses. A search keeps the rows that lead to a match;
//! a double-click on a keyframe makes its layer the one drawn on and goes to its first frame. The
//! tree is `flare_editor::explorer`, made again only when the document changes.

use egui::{CollapsingHeader, ScrollArea, Ui};
use flare_core::LayerId;
use flare_editor::explorer::{ElementKind, Outline, outline};

use crate::workspace::*;

/// The panel's search and the tree it last drew, with the revision it was made for.
#[derive(Default)]
pub(in crate::workspace) struct ExplorerPanel {
    pub(in crate::workspace) query: String,
    cache: Option<(u64, Outline)>,
}

impl Workspace {
    pub(crate) fn movie_explorer_panel(&mut self, ui: &mut Ui) {
        let revision = self.active().revision();
        if self
            .explorer
            .cache
            .as_ref()
            .is_none_or(|(at, _)| *at != revision)
        {
            let tree = outline(self.document());
            self.explorer.cache = Some((revision, tree));
        }
        let hint = tr!(self, "explorer-search");
        ui.add(
            egui::TextEdit::singleline(&mut self.explorer.query)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        ui.weak(tr!(self, "explorer-hint"));
        let query = self.explorer.query.clone();
        let tree = match &self.explorer.cache {
            Some((_, tree)) => tree.filtered(&query),
            None => return,
        };
        let mut goto: Option<(LayerId, u32)> = None;
        ScrollArea::vertical().show(ui, |ui| {
            if tree.scenes.is_empty() && tree.symbols.is_empty() {
                ui.weak(tr!(self, "explorer-none"));
            }
            for scene in &tree.scenes {
                CollapsingHeader::new(scene.name.as_str())
                    .id_salt(("scene", scene.index))
                    .default_open(true)
                    .show(ui, |ui| {
                        for layer in &scene.layers {
                            CollapsingHeader::new(layer.name.as_str())
                                .id_salt(("layer", layer.id.as_uuid()))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for key in &layer.keyframes {
                                        let frame = (key.start + 1).to_string();
                                        let head =
                                            tr!(self, "explorer-frame", &[("number", &frame)]);
                                        if ui.selectable_label(false, head).double_clicked() {
                                            goto = Some((layer.id, key.start));
                                        }
                                        for element in &key.elements {
                                            let text =
                                                self.explorer_element_text(element.kind, &tree);
                                            ui.indent(
                                                ("element", key.start, element.index),
                                                |ui| ui.weak(text),
                                            );
                                        }
                                    }
                                });
                        }
                    });
            }
            if !tree.symbols.is_empty() {
                CollapsingHeader::new(tr!(self, "explorer-symbols"))
                    .id_salt("symbols")
                    .default_open(true)
                    .show(ui, |ui| {
                        for symbol in &tree.symbols {
                            let uses = symbol.uses.to_string();
                            let used = tr!(self, "explorer-uses", &[("count", &uses)]);
                            ui.label(format!(
                                "{} · {} · {}",
                                symbol.name,
                                symbol.kind.name(),
                                used
                            ));
                        }
                    });
            }
        });
        if let Some((layer, start)) = goto {
            self.go_to_keyframe(layer, start);
        }
    }

    /// Makes `layer` the one drawn on and goes to the keyframe starting at `start`.
    pub(crate) fn go_to_keyframe(&mut self, layer: LayerId, start: u32) {
        self.select_layer(layer);
        self.set_frame(start);
    }

    /// What an element of a keyframe is called in the panel.
    fn explorer_element_text(&self, kind: ElementKind, tree: &Outline) -> String {
        match kind {
            ElementKind::Shape => tr!(self, "explorer-kind-shape"),
            ElementKind::Bitmap => tr!(self, "explorer-kind-bitmap"),
            ElementKind::Camera => tr!(self, "explorer-kind-camera"),
            ElementKind::Armature => tr!(self, "explorer-kind-armature"),
            ElementKind::Empty => tr!(self, "explorer-kind-empty"),
            ElementKind::Instance(id) => {
                let name = tree
                    .symbols
                    .iter()
                    .find(|s| s.id == id)
                    .map_or("?", |s| s.name.as_str());
                tr!(self, "explorer-kind-instance", &[("name", name)])
            }
        }
    }
}
