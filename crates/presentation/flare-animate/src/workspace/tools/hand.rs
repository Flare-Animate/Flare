//! The Hand tool: a drag on the stage pans the view. It stays in hand when the drag is let go,
//! unlike the Rotation tool's quick turn: getting round a large stage takes pan after pan, and a
//! tool that gave itself back after each one would have to be picked again every time. A
//! double-click on its button shows the stage at its real size again.
//!
//! Holding the Space bar lends the stage the Hand, as in Animate: whatever tool is picked, a
//! drag pans while the bar is down, and the tool comes back when it is let go. After a click in
//! the timeline the bar plays and pauses instead.

use egui::{Key, PointerButton, Response};

use crate::workspace::*;

impl Workspace {
    /// Getting round the stage lets go of the selection, as starting to draw does, so its box
    /// is not left over the drawing while the view moves.
    pub(in crate::workspace) fn view_tool_picked(&mut self, tool: Tool) {
        if tool.only_views() {
            self.selected = None;
            self.also_selected.clear();
            self.selected_anchor = None;
        }
    }

    /// The stage at its real size (100%), centered in the view, keeping any turn: what a
    /// double-click on the Hand tool's button does.
    pub fn view_actual_size(&mut self) {
        self.stage_view.reset();
        self.set_stage_percent(100.0);
    }

    /// The Hand's drag on the stage: the view follows the pointer.
    pub(in crate::workspace) fn hand_stage(&mut self, response: &Response) {
        if self.tool == Tool::Hand && response.dragged_by(PointerButton::Primary) {
            self.stage_view.pan_by(response.drag_delta());
        }
    }

    /// Follows the Space bar: it lends the Hand when pressed with no button down, nothing being
    /// typed and the timeline's frames not in focus, and gives it back once both the bar and
    /// the button are up, so a pan started with it ends where the drag does.
    pub(in crate::workspace) fn follow_space_hand(&mut self, ctx: &egui::Context) {
        let (space, modifiers, button) = ctx.input(|i| {
            (
                i.key_down(Key::Space),
                i.modifiers.any(),
                i.pointer.any_down(),
            )
        });
        if self.space_hand {
            self.space_hand = space || button;
        } else {
            self.space_hand = space
                && !modifiers
                && !button
                && !self.frame_focus.on_frames
                && !ctx.egui_wants_keyboard_input()
                && self.tool != Tool::Text;
        }
    }

    /// The tool the stage acts with: the Hand while the Space bar lends it, else the one picked.
    pub(in crate::workspace) fn lend_space_hand(&mut self) -> Option<Tool> {
        self.space_hand
            .then(|| std::mem::replace(&mut self.tool, Tool::Hand))
    }

    /// Whether the Space bar is lending the stage the Hand.
    pub fn space_hand(&self) -> bool {
        self.space_hand
    }

    /// The Zoom tool's click: in by half again about the pointer, out with Alt.
    pub(in crate::workspace) fn zoom_click(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        extent: egui::Vec2,
    ) {
        if self.tool == Tool::Zoom
            && response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            let factor = if ui.input(|i| i.modifiers.alt) {
                1.0 / 1.5
            } else {
                1.5
            };
            self.stage_view.zoom_about(p, factor, response.rect, extent);
        }
    }
}
