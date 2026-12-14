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
