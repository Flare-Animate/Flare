//! Frames selected by dragging a box over the timeline's rows, across several layers at once, as
//! in Animate; and a click on a frame selecting what it shows on the stage.

use super::timeline::Layout;
use super::timeline_layer_drag::Grab;
use super::*;

impl Workspace {
    /// Starts a box of frames at row `row`, frame `frame`.
    pub(super) fn begin_frame_box(&mut self, row: usize, frame: u32) {
        self.timeline_grab = Some(Grab::Frames { row, frame });
    }

    /// Stretches the box of frames to the pointer at `p`: the frames between, on every layer
    /// between (folders left out), are selected; the first such layer holds the range, the rest
    /// follow it.
    pub(super) fn update_frame_box(&mut self, rows: &[(usize, usize)], l: &Layout, p: Pos2) {
        let Some(Grab::Frames { row, frame }) = self.timeline_grab else {
            return;
        };
        let to_row = l
            .row_at(p)
            .unwrap_or(if p.y < l.rect.min.y { 0 } else { rows.len() })
            .min(rows.len().saturating_sub(1));
        let to_frame = l.frame_at(p.x).floor().max(0.0) as u32;
        let (top, bottom) = (row.min(to_row), row.max(to_row));
        let layers: Vec<LayerId> = (top..=bottom)
            .filter_map(|i| self.row_layer(rows, i))
            .filter(|id| self.layer(*id).is_some_and(|l| !l.is_folder()))
            .collect();
        let Some((&first, rest)) = layers.split_first() else {
            return;
        };
        self.select_frames(first, frame, to_frame);
        self.frame_range_more = rest.to_vec();
    }

    /// Ends the box of frames.
    pub(super) fn end_frame_box(&mut self) {
        if matches!(self.timeline_grab, Some(Grab::Frames { .. })) {
            self.timeline_grab = None;
        }
    }

    /// Every layer whose frames are selected: the range's own and those a box took in.
    pub(super) fn selected_frame_layers(&self) -> Vec<LayerId> {
        match self.frame_range {
            Some(range) => std::iter::once(range.layer)
                .chain(self.frame_range_more.iter().copied())
                .collect(),
            None => Vec::new(),
        }
    }

    /// A click on frame `frame` of `layer`: what the layer shows there is selected on the stage,
    /// so it can be moved, transformed or tweened at once. A hidden or locked layer, or an empty
    /// frame, selects nothing and lets go of what was selected.
    pub(super) fn select_frame_contents(&mut self, layer: LayerId, frame: u32) {
        self.selected = None;
        self.also_selected.clear();
        let Some(found) = self.layer(layer) else {
            return;
        };
        if found.is_locked() || !found.is_visible() || found.is_folder() {
            return;
        }
        let Some(span) = found.span_covering(frame) else {
            return;
        };
        let start = span.start();
        let count = match span.content() {
            flare_document::Content::Empty => 0,
            _ => span.element_count(),
        };
        let mut all = (0..count).map(|element| SpanRef {
            layer,
            start,
            element,
        });
        self.selected = all.next();
        self.also_selected.extend(all);
    }

    /// What was just selected on the stage is shown in the timeline too, as in Animate: the layer
    /// of the first thing selected becomes the active one, and the frame under the playhead is
    /// selected on every layer that holds something selected. A selection let go leaves the
    /// timeline as it was.
    pub(super) fn timeline_follows_selection(&mut self) {
        let spans = self.selection_all();
        let Some(first) = spans.first() else {
            return;
        };
        let mut layers: Vec<LayerId> = Vec::new();
        for span in &spans {
            if !layers.contains(&span.layer) {
                layers.push(span.layer);
            }
        }
        self.current_layer = Some(first.layer);
        self.select_frames(first.layer, self.frame, self.frame);
        self.frame_range_more = layers.split_off(1);
    }

    /// A plain click on frame `frame` of `layer`: the frame is selected (so a keyframe can then be
    /// dragged), what the layer shows there is selected on the stage, and Properties shows that
    /// object, or the frame when the frame shows nothing.
    pub(super) fn click_frame(&mut self, layer: LayerId, frame: u32) {
        self.select_frames(layer, frame, frame);
        self.select_frame_contents(layer, frame);
        if self.selection_all().is_empty() {
            self.show_props_context(PropsContext::Frame);
        } else {
            self.show_props_context(PropsContext::Object);
        }
    }
}
