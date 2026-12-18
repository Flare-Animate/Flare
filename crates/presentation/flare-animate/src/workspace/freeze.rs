//! Modify > Timeline > Freeze Effects for Export and Unfreeze Effects: the selected frames (or
//! the active layer's frame at the playhead) are frozen on the pixels worker
//! (`flare_runtime::freeze_effects`, which every surface calls), since a picture of each frame
//! of a tween takes too long for a click; the edit that comes back is one undo step. Unfreezing
//! draws nothing, so it is done at once.

use std::sync::Arc;

use flare_commands::Command;
use flare_menubar::MenuAction;
use flare_runtime::PixelJob;
use flare_tools::freeze::FreezeTarget;

use super::*;

/// Pixels to a stage unit of the frozen pictures: one, as a SWF of the stage's size shows them.
const SCALE: u32 = 1;

impl Workspace {
    /// The frames a freeze takes: the selected frames of every selected layer, or else the
    /// active layer's frame at the playhead.
    fn freeze_targets(&self) -> Vec<FreezeTarget> {
        match self.frame_range {
            Some(range) => self
                .selected_frame_layers()
                .into_iter()
                .map(|layer| FreezeTarget {
                    layer,
                    first: range.from.min(range.to),
                    last: range.from.max(range.to),
                })
                .collect(),
            None => self
                .active_layer_id()
                .map(|layer| FreezeTarget {
                    layer,
                    first: self.frame,
                    last: self.frame,
                })
                .into_iter()
                .collect(),
        }
    }

    /// Whether the freeze menu item `action` can run.
    pub(super) fn can_freeze(&self, action: MenuAction) -> bool {
        match action {
            MenuAction::UnfreezeEffects => self.can_unfreeze_effects(),
            _ => self.can_freeze_effects(),
        }
    }

    /// Runs the freeze menu item `action`.
    pub(super) fn freeze(&mut self, action: MenuAction) {
        match action {
            MenuAction::UnfreezeEffects => self.unfreeze_effects(),
            _ => self.freeze_effects(),
        }
    }

    /// Whether a freeze can start: there are frames to take and none is under way.
    fn can_freeze_effects(&self) -> bool {
        self.freezing.is_none() && !self.freeze_targets().is_empty()
    }

    /// Whether a selected frame is frozen, so there is something to unfreeze.
    fn can_unfreeze_effects(&self) -> bool {
        self.freeze_targets().iter().any(|t| {
            self.layer(t.layer).is_some_and(|l| {
                l.spans().iter().any(|s| {
                    s.frozen().is_some() && u64::from(t.first) < s.end() && t.last >= s.start()
                })
            })
        })
    }

    /// Hands the selected frames to the pixels worker to be frozen; a refusal that needs no
    /// drawing (nothing to freeze, a locked layer) is said at once.
    pub(super) fn freeze_effects(&mut self) {
        let Some(scene) = self.scene_id() else { return };
        let targets = self.freeze_targets();
        if let Err(error) = flare_tools::freeze::plan(self.document(), scene, &targets) {
            let message = tr!(self, "msg-freeze", &[("reason", &error.to_string())]);
            self.report(message);
            return;
        }
        let id = self.background.next_id();
        self.freezing = Some(id);
        self.background.submit_pixels(PixelJob::Freeze {
            id,
            document: self.active().snapshot(),
            scene,
            targets,
            scale: SCALE,
            name: tr!(self, "name-frozen-picture"),
        });
        self.settle_inline();
    }

    /// The frozen keyframes came back: applied if the document is still the one they were made
    /// for.
    pub(in crate::workspace) fn freeze_arrived(
        &mut self,
        id: u64,
        document: Arc<flare_document::Document>,
        result: Result<Vec<Command>, String>,
    ) {
        if self.freezing.take_if(|pending| *pending == id).is_none() {
            return;
        }
        if !Arc::ptr_eq(&document, &self.active().snapshot()) {
            self.report(tr!(self, "msg-freeze-changed"));
            return;
        }
        match result {
            Ok(commands) => {
                self.run_batch(commands, "freeze effects for export");
                self.validate_selection();
            }
            Err(reason) => self.report(tr!(self, "msg-freeze", &[("reason", &reason)])),
        }
    }

    /// Puts back the keyframes the frozen runs under the selected frames replaced.
    fn unfreeze_effects(&mut self) {
        let Some(scene) = self.scene_id() else { return };
        let targets = self.freeze_targets();
        match flare_runtime::unfreeze_effects(self.document(), scene, &targets) {
            Ok(commands) => {
                self.run_batch(commands, "unfreeze effects");
                self.validate_selection();
            }
            Err(error) => {
                let message = tr!(self, "msg-unfreeze", &[("reason", &error.to_string())]);
                self.report(message);
            }
        }
    }
}
