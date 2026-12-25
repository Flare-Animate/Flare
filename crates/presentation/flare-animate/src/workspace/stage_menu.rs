//! The menu a right click of the stage opens: what can be done with what is under the pointer, in
//! the order of Animate's own.

use crate::workspace::*;
use flare_menubar::MenuAction;

impl Workspace {
    /// A right click picks what is under the pointer, unless it is already part of the selection
    /// (so the menu acts on all of that), and clicking empty stage clears the selection. With the
    /// Hand, Rotate View or Zoom in hand it picks nothing: a two-finger tap on a trackpad, or a
    /// pen's side button sent as a right click, while getting round the stage left a shape
    /// selected with its box over the drawing.
    pub(super) fn pick_for_stage_menu(&mut self, point: egui::Pos2) {
        if self.tool.only_views() {
            return;
        }
        let hit = self.hit(point);
        match hit {
            Some(span) if self.selection_all().contains(&span) => {}
            _ => self.select_at(point, false),
        }
    }

    pub(super) fn stage_menu(&mut self, ui: &mut egui::Ui) {
        let groups: [&[MenuAction]; 6] = [
            &[
                MenuAction::Cut,
                MenuAction::Copy,
                MenuAction::Paste,
                MenuAction::PasteInPlace,
                MenuAction::Duplicate,
                MenuAction::Delete,
            ],
            &[
                MenuAction::Group,
                MenuAction::Ungroup,
                MenuAction::BreakApart,
                MenuAction::ConvertToSymbol,
                MenuAction::ConvertToBitmap,
            ],
            &[MenuAction::SelectAll, MenuAction::DeselectAll],
            &[MenuAction::Undo, MenuAction::Redo],
            &[MenuAction::ZoomIn, MenuAction::ZoomOut, MenuAction::ZoomFit],
            &[MenuAction::AddShapeHint, MenuAction::RemoveAllShapeHints],
        ];
        for (n, group) in groups.into_iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            for &action in group {
                let button = egui::Button::new(self.label(action));
                if ui.add_enabled(self.is_enabled(action), button).clicked() {
                    self.perform(action);
                    ui.close();
                }
            }
        }
        // A shape hint under the pointer, when the right-click found one: its own item, since it
        // has no place in the menu bar.
        if self.can_remove_picked_hint() {
            ui.separator();
            let label = self.tr("menu-item-remove-shape-hint");
            if ui.button(label).clicked() {
                self.remove_picked_hint();
                ui.close();
            }
        }
    }
}
