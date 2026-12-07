//! The model of the person's own the mannequin wears (View > Mannequin, and the Mannequin
//! panel): chosen from the project's models or the built-in body, imported from a file, taken
//! out again. Reading, storing and removing are `flare_editor::model_library`'s, the same
//! `flare mannequin` and the MCP server use, so each is one undo step; wearing it is
//! `flare-mannequin`'s.

use std::sync::Arc;

use egui::Ui;
use flare_editor::model_library;
use flare_mannequin::CustomModel;

use crate::workspace::{DialogRequest, Workspace};

/// The model being worn, read back from the project, kept while the project's copy of it stays
/// as it was. `token` changes when a model is read again, so a picture made of the old one is
/// made again.
pub(crate) struct Wearing {
    name: String,
    payload: Vec<u8>,
    model: Arc<CustomModel>,
    token: u64,
}

impl Workspace {
    /// The model the figure wears, and a token that tells one reading of it from another; `None`
    /// for the built-in body, or when the model chosen is no longer in the project (an undo took
    /// it out) or does not read.
    pub(crate) fn mannequin_model(&self) -> Option<(Arc<CustomModel>, u64)> {
        let name = self.mannequin.wear.as_deref()?;
        let asset = model_library::find(self.document(), name)?;
        let mut cache = self.mannequin.wearing.borrow_mut();
        if let Some(wearing) = cache.as_ref()
            && wearing.name == asset.name()
            && wearing.payload == asset.payload()
        {
            return Some((wearing.model.clone(), wearing.token));
        }
        let model = Arc::new(CustomModel::from_bytes(asset.payload()).ok()?);
        let token = cache.as_ref().map_or(1, |w| w.token + 1);
        *cache = Some(Wearing {
            name: asset.name().to_owned(),
            payload: asset.payload().to_vec(),
            model: model.clone(),
            token,
        });
        Some((model, token))
    }

    /// The names of the project's models.
    pub fn mannequin_model_names(&self) -> Vec<String> {
        self.document()
            .model_assets()
            .iter()
            .map(|asset| asset.name().to_owned())
            .collect()
    }

    /// The model the figure wears, by name; `None` if it wears the built-in body.
    pub fn mannequin_model_name(&self) -> Option<&str> {
        let name = self.mannequin.wear.as_deref()?;
        model_library::find(self.document(), name).map(|asset| asset.name())
    }

    /// Makes the figure wear the model called `name` of the project, or the built-in body for
    /// `None`. Whether there is such a model.
    pub fn use_mannequin_model(&mut self, name: Option<&str>) -> bool {
        match name {
            None => {
                self.mannequin.wear = None;
                true
            }
            Some(name) if model_library::find(self.document(), name).is_some() => {
                self.mannequin.wear = Some(name.trim().to_owned());
                true
            }
            Some(_) => false,
        }
    }

    /// The next model: the built-in body, then each of the project's in turn, then the built-in
    /// body again.
    pub fn cycle_mannequin_model(&mut self) {
        let names = self.mannequin_model_names();
        let next = match self.mannequin_model_name() {
            None => names.first().cloned(),
            Some(current) => names
                .iter()
                .position(|n| n == current)
                .and_then(|at| names.get(at + 1))
                .cloned(),
        };
        self.mannequin.wear = next;
    }

    /// Adds the model in `bytes` (a glTF, GLB or OBJ file) to the project as `name` (replacing
    /// one of that name) as one undo step, and makes the figure wear it. Says why when it cannot.
    pub fn import_mannequin_model(&mut self, name: &str, bytes: &[u8]) -> bool {
        let label = tr!(self, "mannequin-model-import-label");
        let outcome = model_library::import(self.document(), name, bytes)
            .map_err(|e| e.to_string())
            .and_then(|(command, summary)| {
                self.active_mut()
                    .apply_labeled([command], &label)
                    .map(|()| summary)
                    .map_err(|e| e.to_string())
            });
        match outcome {
            Ok(summary) => {
                let triangles = summary.triangles.to_string();
                self.mannequin.wear = Some(summary.name.clone());
                let message = tr!(
                    self,
                    "mannequin-model-imported",
                    &[("name", &summary.name), ("triangles", &triangles)]
                );
                self.report(message);
                true
            }
            Err(error) => {
                self.mannequin_model_failed(name, &error);
                false
            }
        }
    }

    /// Says the model called `name` could not be brought in.
    pub fn mannequin_model_failed(&mut self, name: &str, error: &str) {
        let message = tr!(
            self,
            "mannequin-model-cannot-import",
            &[("name", name), ("error", error)]
        );
        self.report(message);
    }

    /// Takes the model being worn out of the project, as one undo step; the figure goes back to
    /// the built-in body.
    pub fn remove_mannequin_model(&mut self) -> bool {
        let Some(name) = self.mannequin_model_name().map(str::to_owned) else {
            return false;
        };
        let label = tr!(self, "mannequin-model-remove-label");
        let removed = model_library::remove(self.document(), &name)
            .ok()
            .and_then(|command| self.active_mut().apply_labeled([command], &label).ok());
        if removed.is_some() {
            self.mannequin.wear = None;
        }
        removed.is_some()
    }

    /// The model row of the Mannequin panel: which model the figure wears, and Import and Remove.
    pub(crate) fn mannequin_model_row(&mut self, ui: &mut Ui) {
        let names = self.mannequin_model_names();
        let built_in = tr!(self, "mannequin-model-built-in");
        let current = self.mannequin_model_name().map(str::to_owned);
        let mut chosen: Option<Option<String>> = None;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("mannequin-model")
                .selected_text(current.clone().unwrap_or_else(|| built_in.clone()))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), &built_in).clicked() {
                        chosen = Some(None);
                    }
                    for name in &names {
                        let on = current.as_deref() == Some(name.as_str());
                        if ui.selectable_label(on, name).clicked() {
                            chosen = Some(Some(name.clone()));
                        }
                    }
                });
            if ui.button(tr!(self, "mannequin-model-import")).clicked() {
                self.dialog = Some(DialogRequest::ImportMannequinModel);
            }
            if ui
                .add_enabled(
                    current.is_some(),
                    egui::Button::new(tr!(self, "mannequin-model-remove")),
                )
                .clicked()
            {
                self.remove_mannequin_model();
            }
        });
        if let Some(name) = chosen {
            self.use_mannequin_model(name.as_deref());
        }
        ui.weak(tr!(self, "mannequin-model-hint"));
    }
}
