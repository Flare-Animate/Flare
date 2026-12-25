//! The Picture choice for new shapes: a library picture as the fill the shapes drawn next are
//! given, tiled or shown once, placed at each shape's top-left corner, as the selected shape's
//! Picture fill places it.

use egui::Ui;
use flare_core::BitmapId;
use flare_ui::chrome;

use crate::workspace::Workspace;

impl Workspace {
    /// The library pictures, by id and name, in the order the library keeps them.
    pub(in crate::workspace) fn library_pictures(&self) -> Vec<(BitmapId, String)> {
        self.document()
            .bitmaps()
            .iter()
            .map(|bitmap| (bitmap.id(), bitmap.name().to_owned()))
            .collect()
    }

    /// A row choosing a library picture, the chooser's text saying which is chosen.
    pub(in crate::workspace) fn picture_combo(&mut self, ui: &mut Ui, salt: &str) {
        let pictures = self.library_pictures();
        let (picture, choose, none) = (
            tr!(self, "opt-picture"),
            tr!(self, "opt-picture-choose"),
            tr!(self, "opt-picture-none"),
        );
        chrome::row(ui, &picture, |ui| {
            let selected = self
                .paint
                .picture
                .and_then(|id| pictures.iter().find(|(known, _)| *known == id))
                .map_or_else(|| choose.clone(), |(_, name)| name.clone());
            egui::ComboBox::from_id_salt(salt)
                .width(120.0)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    if pictures.is_empty() {
                        ui.weak(&none);
                    }
                    for (id, name) in &pictures {
                        ui.selectable_value(&mut self.paint.picture, Some(*id), name);
                    }
                });
        });
    }

    /// The controls for a picture fill on new shapes: the switch, then (when on) the library
    /// picture and how it is placed.
    pub(in crate::workspace) fn new_shape_picture_controls(&mut self, ui: &mut Ui) {
        let (picture, tiled, smooth) = (
            tr!(self, "opt-picture-new"),
            tr!(self, "opt-tiled"),
            tr!(self, "opt-smooth"),
        );
        chrome::row(ui, &picture, |ui| {
            ui.checkbox(&mut self.paint.picture_new, "");
        });
        if !self.paint.picture_new {
            return;
        }
        self.picture_combo(ui, "new_shape_picture");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.paint.picture_tiled, &tiled);
            ui.checkbox(&mut self.paint.picture_smooth, &smooth);
        });
    }
}
