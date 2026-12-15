//! Whether the sounds inside the selected instances' symbols are heard where they show them:
//! a checkbox in the Instance section of the Object tab.

use flare_document::Content;

use super::*;

impl Workspace {
    /// The selected instances, each with whether it is kept silent. Empty when anything
    /// selected is not an instance.
    fn selected_instances_silent(&self) -> Vec<(SpanRef, bool)> {
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for at in self.selection_all() {
            let Some(Content::Instance(instance)) = ops::find_element(self.document(), scene, at)
            else {
                return Vec::new();
            };
            out.push((at, instance.silent()));
        }
        out
    }

    /// Whether the selected instances play the sounds inside them (the first one's setting).
    pub fn selection_plays_sounds(&self) -> Option<bool> {
        self.selected_instances_silent()
            .first()
            .map(|(_, silent)| !silent)
    }

    /// Lets every selected instance play the sounds inside it, or keeps them all silent: one
    /// undo step.
    pub fn set_selection_plays_sounds(&mut self, plays: bool) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let mut document = self.document().clone();
        let mut commands = Vec::new();
        for (at, _) in self.selected_instances_silent() {
            if let Some(more) = flare_tools::playback::set_silent(&document, scene, at, !plays) {
                if let Ok(Some(next)) = flare_commands::apply_all(&document, more.clone()) {
                    document = next;
                }
                commands.extend(more);
            }
        }
        if !commands.is_empty() {
            self.run_batch(commands, "change whether the instance plays its sounds");
        }
    }

    /// The checkbox row in the Instance section.
    pub(super) fn instance_sound_row(&mut self, ui: &mut egui::Ui) {
        let Some(mut plays) = self.selection_plays_sounds() else {
            return;
        };
        let label = tr!(self, "opt-instance-sounds");
        let hint = tr!(self, "opt-instance-sounds-hint");
        flare_ui::chrome::row(ui, &tr!(self, "opt-sound"), |ui| {
            if ui.checkbox(&mut plays, label).on_hover_text(hint).changed() {
                self.set_selection_plays_sounds(plays);
            }
        });
    }
}
