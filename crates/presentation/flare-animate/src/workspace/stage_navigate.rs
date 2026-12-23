//! Zoom and pan of the stage by the wheel, a pinch and the middle button.

use egui::Vec2;

use super::*;

impl Workspace {
    /// A pinch or Ctrl/Cmd+scroll zooms about the cursor; plain scroll and a middle-button drag pan.
    pub(super) fn stage_navigate(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        extent: Vec2,
    ) {
        if response.hovered() {
            // Pinch or Ctrl/Cmd+scroll zooms about the cursor; plain scroll and middle-drag pan.
            let (zoom, scroll, cursor) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zoom != 1.0 {
                self.stage_view.zoom_about(
                    cursor.unwrap_or(response.rect.center()),
                    zoom,
                    response.rect,
                    extent,
                );
            } else if scroll != Vec2::ZERO {
                self.stage_view.pan_by(scroll);
            }
        }
        if response.dragged_by(egui::PointerButton::Middle) {
            self.stage_view.pan_by(response.drag_delta());
        }
    }
}
