//! Modify > Shape > Expand Fill, Soften Fill Edges and Convert Lines to Fills on the selection.
//! The geometry is `flare_tools::grow`, the same one the command line and the MCP server call;
//! the menu uses fixed amounts, and those surfaces take their own.

use flare_menubar::MenuAction;
use flare_tools::grow::{Grow, GrowError, grow_selection};

use super::*;

/// The distance Expand Fill grows a fill by from the menu, in document units.
const MENU_DISTANCE: f64 = 4.0;
/// The distance and bands Soften Fill Edges uses from the menu.
const MENU_SOFTEN_DISTANCE: f64 = 8.0;
const MENU_SOFTEN_STEPS: u32 = 4;

impl Workspace {
    /// Whether a Shape command can act: something is selected to change.
    pub(super) fn can_grow(&self) -> bool {
        self.selection_has_shape()
    }

    /// Runs the Shape command `action` on the selection, as one undo step.
    pub(super) fn grow_selection_action(&mut self, action: MenuAction) {
        let Some(scene) = self.scene_id() else { return };
        let op = match action {
            MenuAction::ExpandFill => Grow::Expand {
                distance: MENU_DISTANCE,
                inset: false,
            },
            MenuAction::SoftenFillEdges => Grow::Soften {
                distance: MENU_SOFTEN_DISTANCE,
                steps: MENU_SOFTEN_STEPS,
                inset: false,
            },
            _ => Grow::LinesToFills,
        };
        let selected = self.selection_all();
        match grow_selection(self.document(), scene, &selected, op) {
            Ok(commands) => self.run_batch(commands, op.key()),
            Err(GrowError::TooIntricate) => {
                let message = self.tr("msg-grow-too-intricate");
                self.report(message);
            }
            Err(_) => {
                let message = self.tr("msg-nothing-to-grow");
                self.report(message);
            }
        }
    }
}
