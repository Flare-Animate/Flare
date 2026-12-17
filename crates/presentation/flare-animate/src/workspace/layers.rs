//! Layers, frames and dragging spans in the timeline.

use flare_commands::{Command, layers};
use flare_core::{LayerId, SceneId};
use flare_document::Layer;
use flare_editor::frames;

use super::timeline_layer_drag::Grab;
use super::*;

impl Workspace {
    // ---- layers and frames -----------------------------------------------------------

    /// The layer frame operations act on: the chosen one, else the first.
    pub(super) fn active_layer(&self) -> Option<&Layer> {
        let layers = self.document().scenes().first()?.timeline().layers();
        self.current_layer
            .and_then(|id| layers.iter().find(|layer| layer.id() == id))
            .or_else(|| layers.first())
    }

    pub fn active_layer_id(&self) -> Option<LayerId> {
        self.active_layer().map(Layer::id)
    }

    pub fn select_layer(&mut self, layer: LayerId) {
        self.current_layer = Some(layer);
    }

    pub fn toggle_layer_visible(&mut self, layer: LayerId) {
        self.layer_edit("change visibility", layer, layers::toggle_visible);
    }

    pub fn toggle_layer_locked(&mut self, layer: LayerId) {
        self.layer_edit("change the lock", layer, layers::toggle_locked);
        self.validate_selection();
    }

    /// Turns the layer into a mask for the layer below it, or back into a normal layer.
    pub fn toggle_layer_mask(&mut self, layer: LayerId) {
        self.layer_edit("change the mask", layer, layers::toggle_mask);
        self.validate_selection();
    }

    /// Turns the layer into a motion guide for the layer below it, or back into a normal layer.
    pub fn toggle_layer_guide(&mut self, layer: LayerId) {
        self.layer_edit("change the motion guide", layer, layers::toggle_guide);
        self.validate_selection();
    }

    /// Makes the layer keep its last drawing on show past its last keyframe, or stop doing so.
    /// New layers do not hold, so a drawing stays on the frames its keyframe covers.
    pub fn toggle_layer_hold(&mut self, layer: LayerId) {
        let hold = !self.layer(layer).is_some_and(Layer::is_hold);
        self.layer_edit("change the hold", layer, |document, scene, layer| {
            layers::set_hold(document, scene, layer, hold)
        });
    }

    /// Asks `flare_commands::layers` for the commands that do `build` to `layer`, and runs them. A
    /// layer that is no longer there is not worth a message; any other refusal is shown.
    fn layer_edit(
        &mut self,
        what: &str,
        layer: LayerId,
        build: impl FnOnce(&Document, SceneId, LayerId) -> Result<Vec<Command>, layers::LayerRefusal>,
    ) {
        let Some(scene) = self.scene_id() else { return };
        match build(self.document(), scene, layer) {
            Ok(commands) => self.run_batch(commands, what),
            Err(layers::LayerRefusal::NoSuchLayer) => {}
            Err(refusal) => self.report(refusal.to_string()),
        }
    }

    pub(super) fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.document()
            .scenes()
            .first()?
            .timeline()
            .layers()
            .iter()
            .find(|l| l.id() == id)
    }

    pub fn rename_active_layer(&mut self, name: &str) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match layers::rename(scene, layer, name) {
            Ok(commands) => self.run_batch(commands, "rename the layer"),
            Err(refusal) => self.report(refusal.to_string()),
        }
        self.validate_selection();
    }

    pub fn delete_active_layer(&mut self) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match layers::delete(self.document(), scene, layer) {
            Ok(commands) => {
                self.run_batch(commands, "delete the layer");
                self.validate_selection();
                self.current_layer = None;
            }
            Err(refusal) => self.report(refusal.to_string()),
        }
    }

    /// Moves the active layer up (`-1`) or down (`+1`) in the stacking order.
    pub fn move_active_layer(&mut self, direction: i32) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        match layers::move_by(self.document(), scene, layer, direction) {
            Ok(commands) => self.run_batch(commands, "move the layer"),
            Err(refusal) => self.report(refusal.to_string()),
        }
        self.validate_selection();
    }

    /// What a frame operation is called in a message, in the interface's language.
    fn frame_op_name(&self, op: FrameOp) -> String {
        self.tr(match op {
            FrameOp::InsertFrame => "msg-op-insert-frame",
            FrameOp::RemoveFrame => "msg-op-remove-frame",
            FrameOp::InsertKeyframe => "msg-op-insert-keyframe",
            FrameOp::InsertBlankKeyframe => "msg-op-insert-blank-keyframe",
            FrameOp::ClearKeyframe => "msg-op-clear-keyframe",
            FrameOp::ConvertToKeyframes => "msg-op-convert-keyframes",
        })
    }

    /// Runs a frame operation on the active layer at the current frame; with frames selected on
    /// several layers by a box, on each of them, as one undo step.
    pub fn frame_edit(&mut self, op: FrameOp) {
        // On the selected frames, while the playhead is among them: a selection left behind
        // elsewhere does not take the key from the frame at the playhead.
        if matches!(op, FrameOp::RemoveFrame | FrameOp::ClearKeyframe)
            && let Some(range) = self.frame_range
            && (range.from..=range.to).contains(&self.frame)
        {
            return self.frame_range_edit(op, range.from, range.to);
        }
        let layers = self.selected_frame_layers();
        if layers.len() > 1 {
            return self.frame_edit_on(op, &layers);
        }
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer()) else {
            return;
        };
        let at = Self::frame_op_target(op, layer, self.frame);
        let commands = Self::frame_op_commands(op, scene, layer, at);
        match commands {
            Some(commands) => {
                self.run_batch(commands, op.label());
                self.set_frame(at);
                self.validate_selection();
            }
            None => self.report_frame_op_refused(op),
        }
    }

    /// Where `op` acts on `layer` with the playhead at `frame`: F7 on a frame that is already a
    /// keyframe puts the blank keyframe on the next frame, as in Animate, and the playhead
    /// follows it there.
    fn frame_op_target(op: FrameOp, layer: &Layer, frame: u32) -> u32 {
        let on_key = layer.spans().iter().any(|s| s.start() == frame);
        if op == FrameOp::InsertBlankKeyframe && on_key {
            frame.saturating_add(1)
        } else {
            frame
        }
    }

    /// [`Self::frame_edit`] on each of `layers`: the layers where it cannot be done are left as
    /// they are, and only when it can be done on none is that said.
    fn frame_edit_on(&mut self, op: FrameOp, layers: &[LayerId]) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let mut moved_to = self.frame;
        let commands: Vec<_> = layers
            .iter()
            .filter_map(|id| self.layer(*id))
            .filter_map(|layer| {
                let at = Self::frame_op_target(op, layer, self.frame);
                let commands = Self::frame_op_commands(op, scene, layer, at)?;
                moved_to = moved_to.max(at);
                Some(commands)
            })
            .flatten()
            .collect();
        if commands.is_empty() {
            return self.report_frame_op_refused(op);
        }
        self.run_batch(commands, op.label());
        self.set_frame(moved_to);
        self.validate_selection();
    }

    pub(super) fn report_frame_op_refused(&mut self, op: FrameOp) {
        let text = tr!(
            self,
            "msg-cannot-at-frame",
            &[
                ("op", &self.frame_op_name(op)),
                ("frame", &(self.frame + 1).to_string()),
            ],
        );
        self.report(text);
    }

    fn frame_op_commands(
        op: FrameOp,
        scene: SceneId,
        layer: &Layer,
        frame: u32,
    ) -> Option<Vec<flare_commands::Command>> {
        match op {
            FrameOp::InsertFrame => frames::insert_frame(scene, layer, frame),
            FrameOp::RemoveFrame => frames::remove_frame(scene, layer, frame),
            FrameOp::InsertKeyframe => frames::insert_keyframe(scene, layer, frame),
            FrameOp::InsertBlankKeyframe => frames::insert_blank_keyframe(scene, layer, frame),
            FrameOp::ClearKeyframe => frames::clear_keyframe(scene, layer, frame),
            FrameOp::ConvertToKeyframes => frames::convert_to_keyframes(scene, layer, frame),
        }
    }

    // ---- dragging spans in the timeline -----------------------------------------------

    /// Starts dragging the span of `layer` under the fractional frame position `at`: its right
    /// edge (within `edge` frames) resizes, a clip's left edge trims its start, its keyframe (or any
    /// frame of a clip) moves it.
    /// False when there is no span there or the press is on a held frame, in which case the drag
    /// selects a box of frames instead.
    pub(super) fn begin_span_drag(&mut self, layer: LayerId, at: f32, edge: f32) -> bool {
        if !at.is_finite() || at < 0.0 {
            return false;
        }
        let frame = at.floor() as u32;
        let Some(found) = self.layer(layer) else {
            return false;
        };
        let Some(span) = found
            .spans()
            .iter()
            .find(|s| s.start() <= frame && u64::from(frame) < s.end())
        else {
            return false;
        };
        // Only a clip has a left edge to trim: on a drawing the first frame is where it is moved.
        let clip = span.duration().get() > 1
            && flare_editor::timeline_view::clip_of(self.document(), span).is_some();
        // A keyframe is dragged only once it is selected (a click picks it), as in Animate: a
        // press on one that is not starts a box of frames from it instead.
        let picked = self
            .frame_range
            .is_some_and(|r| r.layer == layer && r.from == span.start() && r.to == span.start());
        if frame == span.start() && !clip && !picked {
            return false;
        }
        let grab = if span.end() as f32 - at <= edge {
            SpanGrab::Resize
        } else if clip && at - span.start() as f32 <= edge {
            SpanGrab::TrimStart
        } else if frame == span.start() || clip {
            SpanGrab::Move {
                offset: frame - span.start(),
            }
        } else {
            // A press on a held frame starts a box of frames instead, as in Animate: the
            // keyframe itself (or the frames once selected) is what is dragged along.
            return false;
        };
        self.timeline_grab = Some(Grab::Span(SpanDrag {
            layer,
            start: span.start(),
            grab,
            frame,
            onto: layer,
            copy: false,
            below: false,
        }));
        true
    }

    /// Follows the pointer to `frame`, over the row of `onto` when it is over one.
    pub(super) fn update_span_drag(&mut self, frame: u32, onto: Option<LayerId>) {
        if let Some(Grab::Span(drag)) = &mut self.timeline_grab {
            drag.frame = frame;
            if let Some(onto) = onto {
                drag.onto = onto;
            }
        }
    }

    /// Where the dragged span would land: (layer, start, duration). A moved span lands on the
    /// row under the pointer; a resized one stays on its own.
    pub(super) fn span_drag_preview(&self) -> Option<(LayerId, u32, u32)> {
        let Some(Grab::Span(drag)) = self.timeline_grab else {
            return None;
        };
        if drag.below {
            return None;
        }
        if let SpanGrab::Range { last, offset } = drag.grab {
            let length = last.saturating_sub(drag.start).saturating_add(1);
            return Some((drag.onto, drag.frame.saturating_sub(offset), length));
        }
        let span = self
            .layer(drag.layer)?
            .spans()
            .iter()
            .find(|s| s.start() == drag.start)?;
        Some(match drag.grab {
            SpanGrab::Move { offset } => (
                drag.onto,
                drag.frame.saturating_sub(offset),
                span.duration().get(),
            ),
            SpanGrab::Resize => (
                drag.layer,
                drag.start,
                drag.frame
                    .saturating_add(1)
                    .saturating_sub(drag.start)
                    .max(1),
            ),
            SpanGrab::TrimStart => {
                let end = u32::try_from(span.end()).ok()?;
                let to = drag.frame.min(end.saturating_sub(1));
                (drag.layer, to, end - to)
            }
            SpanGrab::Range { .. } => return None,
        })
    }

    pub(super) fn end_span_drag(&mut self) {
        let Some((layer, start, duration)) = self.span_drag_preview() else {
            self.timeline_grab = None;
            return;
        };
        let Some(Grab::Span(drag)) = self.timeline_grab.take() else {
            return;
        };
        let (Some(scene), Some(found), Some(onto)) =
            (self.scene_id(), self.layer(drag.layer), self.layer(layer))
        else {
            return;
        };
        let copied = drag.copy && matches!(drag.grab, SpanGrab::Move { .. });
        if copied || matches!(drag.grab, SpanGrab::Range { .. }) {
            return self.place_dragged_frames(drag, start, duration);
        }
        let (commands, what) = match drag.grab {
            // Dropped over other frames, the span replaces them, on its own row or another.
            // A keyframe dragged along its own row: the one before holds the frames it leaves.
            SpanGrab::Move { offset: 0 } if layer == drag.layer => (
                frames::move_keyframe(scene, found, drag.start, start),
                "move",
            ),
            SpanGrab::Move { .. } | SpanGrab::Range { .. } => (
                frames::drop_span(scene, found, drag.start, onto, start),
                "move",
            ),
            SpanGrab::Resize => (
                frames::resize_span(scene, found, drag.start, duration),
                "resize",
            ),
            SpanGrab::TrimStart => (
                flare_editor::media::trim_start(scene, found, drag.start, start),
                "trim",
            ),
        };
        let unchanged = match drag.grab {
            SpanGrab::Move { .. } | SpanGrab::Range { .. } => {
                start == drag.start && layer == drag.layer
            }
            SpanGrab::Resize => found
                .spans()
                .iter()
                .find(|s| s.start() == drag.start)
                .is_some_and(|s| s.duration().get() == duration),
            SpanGrab::TrimStart => start == drag.start,
        };
        match commands {
            Some(commands) => {
                self.run_batch(commands, what);
                if self.status.is_none() && layer != drag.layer {
                    self.select_layer(layer);
                }
                self.set_frame(self.frame);
                self.validate_selection();
            }
            None if !unchanged => {
                let key = match what {
                    "move" => "msg-cannot-move-span",
                    "trim" => "media-cannot-trim",
                    _ => "msg-cannot-resize-span",
                };
                self.report(self.tr(key));
            }
            None => {}
        }
    }

    /// Selects frames `a..=b` (either order) of `layer` for copying. A folder has no frames, so
    /// nothing is selected on one.
    pub fn select_frames(&mut self, layer: LayerId, a: u32, b: u32) {
        if self.layer(layer).is_some_and(|l| !l.is_folder()) {
            self.frame_range_more.clear();
            self.frame_range = Some(FrameRange {
                layer,
                from: a.min(b),
                to: a.max(b),
            });
        }
    }

    /// Remembers the selected frames (or, with none selected, the current frame) of the active
    /// layer for Paste Frames, with the sounds heard in them.
    pub fn copy_frames(&mut self) {
        let (layer, from, to) = match self.frame_range {
            Some(r) => (r.layer, r.from, r.to),
            None => match self.active_layer_id() {
                Some(id) => (id, self.frame, self.frame),
                None => return,
            },
        };
        match self
            .layer(layer)
            .and_then(|l| frames::copy_frames_heard(self.document(), l, from, to))
        {
            Some(clip) => {
                self.frame_clipboard = Some(clip);
                self.frame_focus.frames_copied_last = true;
            }
            None => self.report(tr!(self, "msg-nothing-to-copy")),
        }
    }

    /// Pastes the remembered frames onto the active layer starting at the current frame,
    /// replacing what is there, and selects what was pasted.
    pub fn paste_frames(&mut self) {
        let (Some(scene), Some(layer), Some(clip)) = (
            self.scene_id(),
            self.active_layer(),
            self.frame_clipboard.clone(),
        ) else {
            return;
        };
        let id = layer.id();
        match frames::paste_frames(scene, layer, self.frame, &clip) {
            Some(commands) => {
                self.run_batch(commands, "paste frames");
                if self.status.is_none() {
                    self.select_frames(
                        id,
                        self.frame,
                        self.frame.saturating_add(clip.length() - 1),
                    );
                    self.set_frame(self.frame);
                    self.validate_selection();
                }
            }
            None => self.report(tr!(self, "msg-cannot-paste-past-end")),
        }
    }

    /// Adds a folder just above the active layer, in the same folder if it is in one, and puts
    /// the active layer in it. With no layer to hold, the folder goes at the top, empty.
    pub fn add_layer_folder(&mut self) {
        let Some(scene) = self.scene_id() else { return };
        match layers::add_folder(self.document(), scene, self.active_layer_id()) {
            Ok((commands, folder)) => {
                self.run_batch(commands, "add a folder");
                if self.status.is_none() {
                    self.current_layer = Some(folder);
                }
            }
            Err(refusal) => self.report(refusal.to_string()),
        }
    }

    /// Puts the active layer in `folder` (a folder above it), or takes it out with `None`.
    pub fn move_active_layer_to_folder(&mut self, folder: Option<LayerId>) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer_id()) else {
            return;
        };
        self.run_batch(
            layers::set_folder(scene, layer, folder),
            "move the layer into a folder",
        );
        self.validate_selection();
    }

    /// The folders the active layer could go into: those above it, other than the one it is in.
    pub(crate) fn folders_for_active_layer(&self) -> Vec<(LayerId, String)> {
        match (self.scene_id(), self.active_layer_id()) {
            (Some(scene), Some(layer)) => self
                .document()
                .scenes()
                .iter()
                .find(|s| s.id() == scene)
                .map(|s| s.timeline().folders_for(layer))
                .unwrap_or_default()
                .into_iter()
                .map(|l| (l.id(), l.name().to_owned()))
                .collect(),
            _ => Vec::new(),
        }
    }
}

#[path = "layer_ops.rs"]
mod layer_ops;
