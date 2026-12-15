//! Panels torn off the dock, each in a window of its own over the workspace, as Animate's can be.
//! A window's buttons put its panel back with the docked ones or in the strip; its close button
//! closes it until the Window menu opens it again.

use flare_dock::Pane;

use super::rail::PanelChange;
use super::*;

impl Workspace {
    /// Draws every floating panel and makes any change asked for from one.
    pub(super) fn floating_panels(&mut self, ctx: &egui::Context) {
        let floating = self.panels.layout.floating.clone();
        for panel in floating {
            let pane = panel.pane;
            let mut open = true;
            let shown = egui::Window::new(self.tr(pane.key()))
                .id(egui::Id::unique(("floating_panel", pane)))
                .default_pos(panel.at)
                .default_size(panel.size)
                .collapsible(false)
                .resizable(true)
                .open(&mut open)
                .show(ctx, |ui| {
                    self.floating_buttons(ui, pane);
                    self.pane_contents(ui, pane);
                });
            if let Some(shown) = shown {
                let at = shown.response.rect.min;
                self.panels
                    .layout
                    .moved_floating(pane, [at.x, at.y], panel.size);
            }
            if !open {
                self.panels.change = Some(PanelChange::Close(pane));
            }
        }
        self.apply_panel_change();
    }

    /// The row at the top of a floating panel: dock it with the others, or keep it as an icon.
    fn floating_buttons(&mut self, ui: &mut egui::Ui, pane: Pane) {
        ui.horizontal(|ui| {
            for (icon, key, change) in [
                ("panel-dock", "strip-dock", PanelChange::Dock(pane)),
                (
                    "panel-collapse",
                    "strip-collapse-to-icon",
                    PanelChange::Collapse(pane),
                ),
            ] {
                let hint = self.tr(key);
                if flare_ui::chrome::icon_button(ui, icon, 14.0, false, true, &hint).clicked() {
                    self.panels.change = Some(change);
                }
            }
        });
    }
}
