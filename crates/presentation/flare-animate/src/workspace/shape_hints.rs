//! Shape hints on the stage (Animate's shape hints): the lettered dots of the shape tween at the
//! playhead, dragged onto the outlines, and the Modify > Shape commands that add and clear them.
//! The edits are `flare_tools::hints`, which the command line and the MCP server make too. A dot
//! shows on the first frame of its tween (its start points) and on the frame the tween ends on
//! (its end points), and only under the selection tools.

use egui::Pos2;
use flare_tools::hints::{self, HintSide, HintToolError};
use glamx::DVec2;

use super::*;

/// How far (in document units) a press on a dot must move before it counts as a drag.
const DRAG_SLOP: f64 = 0.5;

/// A dot a press took hold of: which hint and end, where the press was and where the pointer is.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct HintDrag {
    pub(in crate::workspace) index: usize,
    pub(in crate::workspace) side: HintSide,
    pub(in crate::workspace) press: DVec2,
    pub(in crate::workspace) at: DVec2,
    pub(in crate::workspace) frame: u32,
}

/// The hint dots' state: the drag in progress, and the dot a right-click found for the stage menu.
#[derive(Default)]
pub(in crate::workspace) struct HintState {
    pub(in crate::workspace) drag: Option<HintDrag>,
    pub(in crate::workspace) picked: Option<(usize, HintSide)>,
}

/// A dot to draw: its letter, which end it is, where it is and whether it lies on its outline.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct HintDot {
    pub(in crate::workspace) index: usize,
    pub(in crate::workspace) letter: char,
    pub(in crate::workspace) side: HintSide,
    pub(in crate::workspace) at: DVec2,
    pub(in crate::workspace) placed: bool,
}

/// The message key for a refused hint edit.
fn refusal_key(error: &HintToolError) -> &'static str {
    match error {
        HintToolError::NoShapeTween | HintToolError::NoSuchLayer => "hint-err-no-tween",
        HintToolError::Locked => "hint-err-locked",
        HintToolError::Full => "hint-err-full",
        HintToolError::NoShape => "hint-err-no-shape",
        HintToolError::NoSuchHint(_) => "hint-err-no-hint",
    }
}

impl Workspace {
    /// The dots to draw at the playhead: the start points on the tween's first frame, the end
    /// points on the frame it ends on, and none on any other frame.
    pub(in crate::workspace) fn shape_hint_dots(&self) -> Vec<HintDot> {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return Vec::new();
        };
        let Some(view) = hints::view(self.document(), scene, layer, self.frame) else {
            return Vec::new();
        };
        let side = if self.frame == view.tween.start {
            HintSide::Start
        } else if view.tween.side == HintSide::End {
            HintSide::End
        } else {
            return Vec::new();
        };
        view.hints
            .iter()
            .enumerate()
            .map(|(index, h)| {
                let (at, placed) = match side {
                    HintSide::Start => (h.start, h.start_placed),
                    HintSide::End => (h.end, h.end_placed),
                };
                HintDot {
                    index,
                    letter: h.letter,
                    side,
                    at,
                    placed,
                }
            })
            .collect()
    }

    /// The dot under a point of the stage (document units), if one is within the handles' reach.
    pub(in crate::workspace) fn shape_hint_dot_at(&self, point: Pos2) -> Option<(usize, HintSide)> {
        let reach = f64::from(self.handle_radius);
        let p = DVec2::new(f64::from(point.x), f64::from(point.y));
        self.shape_hint_dots()
            .into_iter()
            .map(|d| (d.index, d.side, (d.at - p).length()))
            .filter(|&(_, _, distance)| distance <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, side, _)| (index, side))
    }

    /// A press on a dot of the shape tween at the playhead takes it hold, under the selection
    /// tools. True when it did, so the press starts nothing else.
    pub(in crate::workspace) fn begin_hint_drag(&mut self, point: Pos2) -> bool {
        if !matches!(
            self.tool,
            Tool::Select | Tool::Subselection | Tool::FreeTransform
        ) {
            return false;
        }
        let Some((index, side)) = self.shape_hint_dot_at(point) else {
            return false;
        };
        let press = DVec2::new(f64::from(point.x), f64::from(point.y));
        self.springs.hints.drag = Some(HintDrag {
            index,
            side,
            press,
            at: press,
            frame: self.frame,
        });
        true
    }

    /// The pointer moved while a dot is held: the dot follows it on the stage.
    pub(in crate::workspace) fn update_hint_drag(&mut self, point: Pos2) {
        if let Some(drag) = self.springs.hints.drag.as_mut() {
            drag.at = DVec2::new(f64::from(point.x), f64::from(point.y));
        }
    }

    /// The pointer let go of a dot: the hint moves to where it was dropped, snapped to the outline,
    /// as one undo step. A press that did not move is no edit, and a cancelled one changes nothing.
    pub(in crate::workspace) fn end_hint_drag(&mut self, cancelled: bool) {
        let Some(drag) = self.springs.hints.drag.take() else {
            return;
        };
        if cancelled || (drag.at - drag.press).length() < DRAG_SLOP {
            return;
        }
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match hints::move_hint(
            self.document(),
            scene,
            layer,
            drag.frame,
            drag.index,
            drag.side,
            drag.at,
        ) {
            Ok(commands) => {
                self.run_batch(commands, "move shape hint");
                let message = self.tr("hint-moved");
                self.report(message);
            }
            Err(error) => {
                let message = self.tr(refusal_key(&error));
                self.report(message);
            }
        }
    }

    /// Drops a held dot without moving its hint.
    pub(in crate::workspace) fn cancel_hint_drag(&mut self) -> bool {
        self.springs.hints.drag.take().is_some()
    }

    /// Whether a shape hint can be added at the playhead: a shape tween there on an unlocked layer
    /// with room for one more.
    pub(in crate::workspace) fn can_add_shape_hint(&self) -> bool {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return false;
        };
        hints::add(self.document(), scene, layer, self.frame).is_ok()
    }

    /// Whether the shape tween at the playhead has any hints to take away.
    pub(in crate::workspace) fn has_shape_hints(&self) -> bool {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return false;
        };
        hints::view(self.document(), scene, layer, self.frame).is_some_and(|v| !v.hints.is_empty())
    }

    /// Whether the stage's menu has a hint under the pointer to take away.
    pub(in crate::workspace) fn can_remove_picked_hint(&self) -> bool {
        self.springs.hints.picked.is_some()
    }

    /// Modify > Shape > Add Shape Hint: a hint at the centre of both shapes, as one undo step.
    pub(in crate::workspace) fn add_shape_hint(&mut self) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match hints::add(self.document(), scene, layer, self.frame) {
            Ok(commands) => {
                self.run_batch(commands, "add shape hint");
                let message = self.tr("hint-added");
                self.report(message);
            }
            Err(error) => {
                let message = self.tr(refusal_key(&error));
                self.report(message);
            }
        }
    }

    /// Modify > Shape > Remove All Hints: every hint of the shape tween at the playhead.
    pub(in crate::workspace) fn clear_shape_hints(&mut self) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match hints::clear(self.document(), scene, layer, self.frame) {
            Ok(commands) => {
                self.run_batch(commands, "clear shape hints");
                let message = self.tr("hint-cleared");
                self.report(message);
            }
            Err(error) => {
                let message = self.tr(refusal_key(&error));
                self.report(message);
            }
        }
    }

    /// The stage menu's Remove Hint: the hint under the pointer when it was right-clicked.
    pub(in crate::workspace) fn remove_picked_hint(&mut self) {
        let Some((index, _)) = self.springs.hints.picked.take() else {
            return;
        };
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match hints::remove(self.document(), scene, layer, self.frame, index) {
            Ok(commands) => {
                self.run_batch(commands, "remove shape hint");
                let message = self.tr("hint-removed");
                self.report(message);
            }
            Err(error) => {
                let message = self.tr(refusal_key(&error));
                self.report(message);
            }
        }
    }
}
