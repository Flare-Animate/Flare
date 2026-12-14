//! Modify > Transform > Remove Transform (Ctrl+Shift+Z), as in Animate: each selected symbol
//! instance or bitmap goes back to its own size, with no rotation or skew, where it stands.

use flare_document::Content;
use flare_tools::ops;
use glamx::DAffine2;

use super::*;

impl Workspace {
    /// Whether anything selected is an instance or a bitmap, whose transform can be removed.
    pub(super) fn selection_has_transform(&self) -> bool {
        let Some(scene) = self.scene_id() else {
            return false;
        };
        self.selection_all().into_iter().any(|at| {
            matches!(
                ops::find_element(self.document(), scene, at),
                Some(Content::Instance(_) | Content::Bitmap(_))
            )
        })
    }

    /// Takes the scale, rotation and skew off every selected instance and bitmap, keeping where
    /// each one's registration point stands: one undo step. Drawings have no transform of their
    /// own and are left as they are.
    pub fn remove_selection_transform(&mut self) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let mut document = self.document().clone();
        let mut commands = Vec::new();
        for at in self.selection_all() {
            let own = match ops::find_element(&document, scene, at) {
                Some(Content::Instance(instance)) => instance.transform().as_affine(),
                Some(Content::Bitmap(bitmap)) => bitmap.transform().as_affine(),
                _ => continue,
            };
            let plain = DAffine2::from_translation(own.translation);
            if plain == own || own.matrix2.determinant() == 0.0 {
                continue;
            }
            // The change is made in the layer's own space; the stage's space differs only on a
            // layer that follows another.
            let local = plain * own.inverse();
            let link = document
                .scenes()
                .iter()
                .find(|s| s.id() == scene)
                .map_or(DAffine2::IDENTITY, |s| {
                    flare_eval::link_matrix(s.timeline(), at.layer, self.frame)
                });
            let on_stage = link * local * link.inverse();
            let Some((more, _)) =
                ops::transform_many_at(&document, scene, &[at], self.frame, on_stage)
            else {
                continue;
            };
            if let Ok(Some(next)) = flare_commands::apply_all(&document, more.clone()) {
                document = next;
            }
            commands.extend(more);
        }
        if commands.is_empty() {
            return self.report(tr!(self, "msg-nothing-transformed"));
        }
        self.run_batch(commands, "remove transform");
        self.validate_selection();
    }
}
