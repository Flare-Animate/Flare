//! Modify › Combine Objects in the workspace: the selected filled shapes of one keyframe are united,
//! intersected, punched or cropped by `flare_tools::combine`, as one undo step. What it refuses is
//! said in the status line, in words the interface has in every language.

use flare_tools::combine::{CombineError, CombineOp, combine};

use crate::workspace::*;

impl Workspace {
    /// Whether two or more elements are selected, which is what a combine needs.
    pub(super) fn selection_can_combine(&self) -> bool {
        self.selection_all().len() >= 2
    }

    /// Combines the selected shapes with `op`, or says why it cannot.
    pub(super) fn combine_selection(&mut self, op: CombineOp) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let targets = self.selection_all();
        match combine(self.document(), scene, &targets, op) {
            Ok(commands) => {
                self.run_batch(commands, "combine objects");
                self.clear_selection();
            }
            Err(error) => {
                let text = match error {
                    CombineError::TooFew => tr!(self, "combine-too-few"),
                    CombineError::NotOneKeyframe => tr!(self, "combine-not-one-keyframe"),
                    CombineError::NotFilled => tr!(self, "combine-not-filled"),
                    CombineError::Nothing => tr!(self, "combine-nothing"),
                };
                self.report(text);
            }
        }
    }
}
