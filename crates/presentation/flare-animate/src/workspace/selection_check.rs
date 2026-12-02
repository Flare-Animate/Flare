//! Keeping the stage's selection to what is still there and on show: after an undo, a delete,
//! a move of the playhead, or a change to the frames edited together.

use flare_core::LayerId;
use flare_tools::ops::SpanRef;

use super::*;

impl Workspace {
    /// What the selection is checked against: the document state, the playhead and the frames
    /// edited together.
    pub(super) fn selection_stamp(&self) -> SelectionStamp {
        (
            self.context_serial,
            self.active().revision(),
            self.frame,
            self.multi_frame_range(),
            self.multi_frame_layer(),
        )
    }

    /// Checks the selection again when the document, the playhead or the bracket has changed
    /// since it was last checked.
    pub(super) fn refresh_selection(&mut self) {
        if self.selection_checked != Some(self.selection_stamp()) {
            self.validate_selection();
        }
    }

    /// Drops a selection whose span no longer exists (after undo, delete or open), or is not on
    /// the stage at the playhead. A keyframe left behind keeps a box, so without this its
    /// handles sat where the playhead's drawing is and a drag turned the one left behind.
    pub(super) fn validate_selection(&mut self) {
        self.selection_checked = Some(self.selection_stamp());
        // Editing multiple frames, every keyframe in the bracket is on the stage (of the one layer
        // whose frames are selected, when that is what is edited), besides the playhead's.
        let (from, to) = self
            .multi_frame_range()
            .map_or((self.frame, self.frame), |r| (r.from(), r.to()));
        let (only, frame) = (self.multi_frame_layer(), u64::from(self.frame));
        if self
            .frame_range
            .is_some_and(|r| self.layer(r.layer).is_none())
        {
            self.frame_range = None;
        }
        if let Some(scene) = self.scene_id() {
            // One pass over the layers answers for every selected span.
            let editable: std::collections::HashMap<(LayerId, u32), usize> = self
                .document()
                .scenes()
                .iter()
                .find(|s| s.id() == scene)
                .into_iter()
                .flat_map(|s| s.timeline().layers())
                .filter(|l| l.is_visible() && !l.is_locked())
                .flat_map(|l| {
                    let ranged = only.is_none_or(|id| l.id() == id);
                    l.spans()
                        .iter()
                        .filter(move |span| {
                            let at_playhead =
                                u64::from(span.start()) <= frame && span.end() > frame;
                            let in_range = span.start() <= to && span.end() > u64::from(from);
                            at_playhead || (ranged && in_range)
                        })
                        .map(|span| ((l.id(), span.start()), span.element_count()))
                })
                .collect();
            let mut all: Vec<SpanRef> = self.selection_all();
            all.retain(|span| {
                editable
                    .get(&(span.layer, span.start))
                    .is_some_and(|count| span.element < *count)
            });
            self.selected = all.first().copied();
            self.also_selected = all.into_iter().skip(1).collect();
        } else {
            self.selected = None;
            self.also_selected.clear();
        }
        if let Some(symbol) = self.library.selected
            && self.document().symbol(symbol).is_none()
        {
            self.library.selected = None;
        }
    }
}

/// The document session, its revision, the playhead and the bracket of multiple-frame editing.
pub(super) type SelectionStamp = (
    u64,
    u64,
    u32,
    Option<flare_editor::loop_range::LoopRange>,
    Option<LayerId>,
);
