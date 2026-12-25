//! The Width tool's saved profiles: a profile the person names, kept in the preferences, given to
//! the stroke selected (or the one the tool works on) as one step, and forgotten. The rules are
//! `flare_tools::width::saved`; the window's part is the list, the name box and the buttons.

use egui::Ui;
use flare_tools::width;

use super::width::refusal;
use crate::workspace::*;

impl Workspace {
    /// The saved profiles: each applies to the stroke selected (or the one the tool works on), its
    /// × forgets it, and a name typed beside Save as keeps the profile of that stroke.
    pub(super) fn width_saved_options(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(tr!(self, "width-saved-title"));
        let (mut apply, mut forget) = (None, None);
        ui.horizontal_wrapped(|ui| {
            for entry in &self.width_profiles {
                if ui.button(&entry.name).clicked() {
                    apply = Some(entry.name.clone());
                }
                if ui
                    .small_button("×")
                    .on_hover_text(tr!(self, "width-saved-forget"))
                    .clicked()
                {
                    forget = Some(entry.name.clone());
                }
            }
        });
        if self.width_profiles.is_empty() {
            ui.label(
                egui::RichText::new(tr!(self, "width-saved-none"))
                    .color(flare_ui::theme::text_dim()),
            );
        }
        let id = egui::Id::NULL.with("saved-width-name");
        let mut name: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        let mut save = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0));
            if ui.button(tr!(self, "width-saved-save")).clicked() {
                save = Some(name.clone());
            }
        });
        ui.data_mut(|d| d.insert_temp(id, name));
        if let Some(name) = save {
            self.save_width_profile(&name);
        }
        if let Some(name) = apply {
            self.apply_saved_width_profile(&name);
        }
        if let Some(name) = forget {
            self.width_profiles = width::saved::without_saved(&self.width_profiles, &name);
        }
    }

    /// Keeps the profile of the stroke the tool works on under `name`, in the preferences.
    pub(in crate::workspace) fn save_width_profile(&mut self, name: &str) {
        let Some(scene) = self.scene_id() else { return };
        let target = self
            .stroked_selection()
            .first()
            .copied()
            .or(self.width_target());
        let Some(target) = target else {
            let text = tr!(self, "width-err-nothing");
            return self.report(text);
        };
        let profile = width::view(self.document(), scene, target).and_then(|v| v.profile);
        let Some(profile) = profile else {
            let text = saved_refusal(self, &width::saved::SavedProfileError::NoProfile);
            return self.report(text);
        };
        match width::saved::SavedProfile::new(name, &profile)
            .and_then(|entry| width::saved::with_saved(&self.width_profiles, entry))
        {
            Ok(list) => self.width_profiles = list,
            Err(error) => {
                let text = saved_refusal(self, &error);
                self.report(text);
            }
        }
    }

    /// Gives the stroke selected (or the one the tool works on) the saved profile called `name`,
    /// as one step.
    pub(in crate::workspace) fn apply_saved_width_profile(&mut self, name: &str) {
        let Some(profile) =
            width::saved::find(&self.width_profiles, name).and_then(|p| p.profile())
        else {
            return;
        };
        let Some(scene) = self.scene_id() else { return };
        let mut targets = self.stroked_selection();
        if targets.is_empty() {
            targets.extend(self.width_target());
        }
        match width::set_profile(self.document(), scene, &targets, Some(profile)) {
            Ok(commands) => self.run_batch(commands, "set the width profile"),
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
    }
}

/// The words for a saved profile that cannot be kept.
pub(super) fn saved_refusal(
    workspace: &Workspace,
    error: &width::saved::SavedProfileError,
) -> String {
    use width::saved::SavedProfileError as E;
    match error {
        E::EmptyName => tr!(workspace, "width-saved-err-name"),
        E::NameTooLong(_) => tr!(workspace, "width-saved-err-long"),
        E::Full => tr!(workspace, "width-saved-err-full"),
        E::NoProfile => tr!(workspace, "width-saved-err-none"),
    }
}
