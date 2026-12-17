//! Merged drawing worked on in parts, as Animate's shapes are: a box or a loop selects the part
//! of it inside, and Modify > Shape > Smooth softens the selected lines and fills.

use egui::Pos2;
use flare_core::{LayerId, SceneId};
use flare_tools::ops;

use super::*;

impl Workspace {
    /// What a loop at the current frame selects: merged drawing it runs across is cut along it
    /// first, as one undo step, so the part inside is what is selected, as in Animate.
    pub(super) fn select_part_of_merged(
        &mut self,
        scene: SceneId,
        polygon: &[Pos2],
    ) -> Vec<SpanRef> {
        let Some((commands, picked)) =
            flare_tools::lasso::split_merged(self.document(), scene, self.frame, polygon)
        else {
            return ops::spans_in_polygon(self.document(), scene, self.frame, polygon);
        };
        self.run_batch(commands, "select part of the drawing");
        self.untouched_cut = Some((
            self.context_serial,
            self.active().revision(),
            picked.clone(),
        ));
        let cut: Vec<(LayerId, u32)> = picked.iter().map(|p| (p.layer, p.start)).collect();
        let mut found: Vec<SpanRef> =
            ops::spans_in_polygon(self.document(), scene, self.frame, polygon)
                .into_iter()
                .filter(|s| !cut.contains(&(s.layer, s.start)))
                .collect();
        found.extend(picked);
        found
    }

    /// Whether Modify > Shape > Smooth has a shape to soften.
    pub(super) fn selection_has_shape(&self) -> bool {
        let Some(scene) = self.scene_id() else {
            return false;
        };
        self.selection_all().iter().any(|at| {
            matches!(
                flare_tools::ops::find_element(self.document(), scene, *at),
                Some(flare_document::Content::Shape(shape)) if shape.text().is_none()
            )
        })
    }

    /// Whether Modify > Shape > Smooth or Union has something to work on: a shape, and for
    /// Union at least two things.
    pub(super) fn can_reshape(&self, action: flare_menubar::MenuAction) -> bool {
        let two =
            action != flare_menubar::MenuAction::UnionShapes || self.selection_all().len() > 1;
        two && self.selection_has_shape()
    }

    /// Modify > Shape > Smooth or Union on the selection.
    pub(super) fn reshape(&mut self, action: flare_menubar::MenuAction) {
        if action == flare_menubar::MenuAction::UnionShapes {
            self.union_selection();
        } else {
            self.smooth_selection();
        }
    }

    /// Modify > Shape > Union: the selected pieces of drawing of one color (and lines of one
    /// style) joined into one, as one undo step, and what they became selected.
    pub(super) fn union_selection(&mut self) {
        let Some(scene) = self.scene_id() else { return };
        let selected = self.selection_all();
        match flare_tools::drawing::join_shapes(self.document(), scene, &selected) {
            Some((commands, picked)) => {
                self.run_batch(commands, "union");
                if self.status.is_none() {
                    self.selected = picked.first().copied();
                    self.also_selected = picked.iter().skip(1).copied().collect();
                    self.validate_selection();
                }
            }
            None => self.report(self.tr("msg-nothing-to-join")),
        }
    }

    /// A drawing cut by a box or a loop only to select part of it is whole again once that part
    /// is let go with nothing done to it, as Animate's shape never comes apart from a selection:
    /// the cut is taken back. Called each frame; nothing happens while the part stays selected or
    /// once anything changed the document.
    pub(super) fn rejoin_untouched_cut(&mut self) {
        let Some((context, revision, picked)) = &self.untouched_cut else {
            return;
        };
        if self.context_serial != *context || self.active().revision() != *revision {
            self.untouched_cut = None;
            return;
        }
        let still = self.selection_all();
        if picked.iter().all(|p| still.contains(p)) {
            return;
        }
        let keyframes: Vec<(LayerId, u32)> = picked.iter().map(|p| (p.layer, p.start)).collect();
        self.untouched_cut = None;
        self.undo();
        // What is selected now in the keyframes that were cut was counted in the cut pieces.
        let still: Vec<SpanRef> = still
            .into_iter()
            .filter(|s| !keyframes.contains(&(s.layer, s.start)))
            .collect();
        self.selected = still.first().copied();
        self.also_selected = still.iter().skip(1).copied().collect();
        self.validate_selection();
    }

    /// Modify > Shape > Smooth: every selected shape softened, as one undo step.
    pub(super) fn smooth_selection(&mut self) {
        let Some(scene) = self.scene_id() else { return };
        let selected = self.selection_all();
        match flare_tools::smooth::smooth_selection(self.document(), scene, &selected) {
            Some(commands) => self.run_batch(commands, "smooth"),
            None => self.report(self.tr("msg-nothing-to-smooth")),
        }
    }
}
