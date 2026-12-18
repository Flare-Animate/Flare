//! Copy, Cut, Paste and Delete on the timeline's frames, and dragging a run of selected frames.
//!
//! After a click among the timeline's frames the plain clipboard keys and Delete act on frames,
//! as they would on what is selected on the stage after a click there. A sound heard in the frames
//! goes with them as an object would: copied, cut, pasted, and taken off by Delete. Delete takes
//! empty frames out, closing the gap between the keyframes either side; frames that hold something
//! are left to the commands that say what they do to them (Remove Frames, Clear Keyframe).

use flare_document::{Content, Layer};
use flare_editor::frames::{self, FramePlacement};

use super::timeline_layer_drag::Grab;
use super::*;

/// Where the clipboard keys and Delete act.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FrameFocus {
    /// The last click was among the timeline's frames, not on the stage.
    pub(super) on_frames: bool,
    /// Frames were copied after anything on the stage, so Paste puts frames back.
    pub(super) frames_copied_last: bool,
}

/// Whether frames `from..=to` of `layer` show nothing: no keyframe, or a blank one.
fn all_empty(layer: &Layer, from: u32, to: u32) -> bool {
    layer
        .spans()
        .iter()
        .filter(|s| s.start() <= to && s.end() > u64::from(from))
        .all(|s| s.element_count() == 1 && matches!(s.content(), Content::Empty))
}

impl Workspace {
    /// Copy (Cmd/Ctrl+C): the frames after a click in the timeline, else what is selected.
    pub(super) fn copy_in_focus(&mut self) {
        self.clip_to_system = true;
        if self.frame_focus.on_frames {
            self.copy_frames();
        } else {
            self.copy_selection();
        }
    }

    /// Cut (Cmd/Ctrl+X): the frames after a click in the timeline, else what is selected.
    pub(super) fn cut_in_focus(&mut self) {
        self.clip_to_system = true;
        if self.frame_focus.on_frames {
            self.cut_frames();
        } else {
            self.cut_selection();
        }
    }

    /// Paste (Cmd/Ctrl+V): frames, at the playhead of the active layer, when the timeline was
    /// clicked last and frames were what was copied last; what was copied on the stage onto every
    /// frame selected in the timeline (or the one clicked), where it was copied from, when the
    /// timeline was clicked last; else what was copied on the stage, at the stage's centre.
    pub(super) fn paste_in_focus(&mut self) {
        let focus = self.frame_focus;
        if focus.on_frames && focus.frames_copied_last && self.frame_clipboard.is_some() {
            self.paste_frames();
        } else if focus.on_frames && !self.clipboard.is_empty() {
            self.paste_onto_frames();
        } else {
            self.paste();
        }
    }

    /// Pastes what was copied on the stage onto each frame selected in the timeline (with none
    /// selected, the playhead's) of their layer, each copy where the original was, as one undo
    /// step: lines copied on one frame stay in the same place on every frame they go onto.
    pub fn paste_onto_frames(&mut self) {
        let (Some(scene), Some((layer, from, to))) = (self.scene_id(), self.frames_in_play())
        else {
            return self.paste_in_place();
        };
        let pasting = match self.clipboard_here() {
            Ok(pasting) => pasting,
            Err(reason) => return self.report(format!("Cannot paste: {reason}")),
        };
        let plan = flare_tools::ops::paste_into_frames(
            pasting.staged.as_ref().unwrap_or(self.document()),
            scene,
            flare_tools::drawing::Target::Layer(layer),
            &pasting.items,
            (from, to),
            glamx::DVec2::ZERO,
            &tr!(self, "name-new-layer", &[("n", "1")]),
        );
        let plan = match plan {
            Ok(plan) => plan,
            Err(flare_tools::ops::PasteRefusal::MissingSymbol) => {
                return self.report(tr!(self, "msg-paste-symbol-missing"));
            }
            Err(refusal) => {
                let name = self.layer(layer).map(|l| l.name().to_owned());
                let (name, reason) = (name.unwrap_or_default(), refusal.to_string());
                let text = tr!(
                    self,
                    "msg-paste-refused",
                    &[("name", &name), ("reason", &reason)]
                );
                return self.report(text);
            }
        };
        if plan.commands.is_empty() {
            return;
        }
        let commands = pasting.carried.into_iter().chain(plan.commands).collect();
        self.run_batch(commands, "paste");
        if self.status.is_none() {
            // Every copy is chosen; the ones on the stage at the playhead stay so.
            self.selected = plan.placed.first().copied();
            self.also_selected = plan.placed.iter().skip(1).copied().collect();
            self.current_layer = Some(plan.layer);
            self.validate_selection();
        }
    }

    /// Delete after a click in the timeline: takes off the sound heard in the selected frames (or
    /// the frame at the playhead) when they show nothing else, or else takes those frames out of
    /// the active layer when none of them shows anything, so the keyframes after
    /// them move up and the gap closes, as one undo step. False when that is not what Delete does
    /// here, so it acts on the stage's selection instead.
    pub(super) fn delete_empty_frames(&mut self) -> bool {
        let (Some(scene), Some((id, from, to))) = (self.scene_id(), self.frames_in_play()) else {
            return false;
        };
        let Some(layer) = self.layer(id) else {
            return false;
        };
        if !all_empty(layer, from, to) {
            return false;
        }
        // A sound heard there goes first, as an object on the stage would: its frames stay.
        if let Some(commands) = frames::remove_sounds(self.document(), scene, layer, from, to) {
            self.run_batch(commands, "delete the sound");
            return true;
        }
        let Some(commands) = frames::remove_frames(scene, layer, from, to) else {
            return false;
        };
        self.run_batch(commands, "remove frames");
        if self.status.is_none() {
            self.frame_range = None;
            self.set_frame(from);
            self.validate_selection();
        }
        true
    }

    /// Starts dragging the frames selected on `layer` when the press, at the fractional frame
    /// `at`, is inside them. False when it is not, so the keyframe under it is dragged instead.
    pub(super) fn begin_frames_drag(&mut self, layer: LayerId, at: f32) -> bool {
        let Some(range) = self
            .frame_range
            .filter(|r| r.layer == layer || self.frame_range_more.contains(&layer))
        else {
            return false;
        };
        // One selected keyframe alone is dragged as a keyframe: the one before it holds the frames
        // it leaves (see `begin_span_drag`).
        if range.from == range.to
            && self.frame_range_more.is_empty()
            && self
                .layer(layer)
                .is_some_and(|l| l.spans().iter().any(|s| s.start() == range.from))
        {
            return false;
        }
        if !at.is_finite() || at < 0.0 || self.layer(layer).is_none_or(Layer::is_locked) {
            return false;
        }
        let frame = at.floor() as u32;
        if frame < range.from || frame > range.to {
            return false;
        }
        self.timeline_grab = Some(Grab::Span(SpanDrag {
            layer,
            start: range.from,
            grab: SpanGrab::Range {
                last: range.to,
                offset: frame - range.from,
            },
            frame,
            onto: layer,
            copy: false,
            below: false,
        }));
        true
    }

    /// Whether the frames being dragged are copied (Alt held) rather than moved when let go.
    pub(super) fn set_span_drag_copy(&mut self, copy: bool) {
        if let Some(Grab::Span(drag)) = &mut self.timeline_grab {
            drag.copy = copy;
        }
    }

    /// Lets go of dragged frames, a selected run or a keyframe copied with Alt, at `start` on the
    /// row they are over: they replace what they land on, as one undo step, and are selected there.
    pub(super) fn place_dragged_frames(&mut self, drag: SpanDrag, start: u32, length: u32) {
        if !self.frame_range_more.is_empty() && matches!(drag.grab, SpanGrab::Range { .. }) {
            return self.place_frames_of_every_layer(drag, start, length);
        }
        let (Some(scene), Some(from), Some(onto)) = (
            self.scene_id(),
            self.layer(drag.layer),
            self.layer(drag.onto),
        ) else {
            return;
        };
        let last = drag.start.saturating_add(length.saturating_sub(1));
        let how = if drag.copy {
            FramePlacement::Copy
        } else {
            FramePlacement::Move
        };
        let unchanged =
            how == FramePlacement::Move && start == drag.start && from.id() == onto.id();
        match frames::place_frames(scene, from, (drag.start, last), onto, start, how) {
            Some(commands) => {
                let what = match how {
                    FramePlacement::Copy => "copy frames",
                    FramePlacement::Move => "move frames",
                };
                self.run_batch(commands, what);
                if self.status.is_none() {
                    if drag.onto != drag.layer {
                        self.select_layer(drag.onto);
                    }
                    self.select_frames(drag.onto, start, start.saturating_add(length - 1));
                    self.set_frame(self.frame);
                    self.validate_selection();
                }
            }
            None if !unchanged => self.report(self.tr("msg-cannot-move-span")),
            None => {}
        }
    }

    /// Lets go of frames selected on several layers: each layer's frames move (or with Alt are
    /// copied) along their own row by the same number of frames, as one undo step.
    fn place_frames_of_every_layer(&mut self, drag: SpanDrag, start: u32, length: u32) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let last = drag.start.saturating_add(length.saturating_sub(1));
        let how = if drag.copy {
            FramePlacement::Copy
        } else {
            FramePlacement::Move
        };
        if how == FramePlacement::Move && start == drag.start {
            return;
        }
        let layers = self.selected_frame_layers();
        let mut commands = Vec::new();
        for id in &layers {
            let Some(layer) = self.layer(*id) else {
                continue;
            };
            if let Some(more) =
                frames::place_frames(scene, layer, (drag.start, last), layer, start, how)
            {
                commands.extend(more);
            }
        }
        if commands.is_empty() {
            return self.report(self.tr("msg-cannot-move-span"));
        }
        let what = match how {
            FramePlacement::Copy => "copy frames",
            FramePlacement::Move => "move frames",
        };
        self.run_batch(commands, what);
        if self.status.is_none() {
            self.frame_range = Some(FrameRange {
                layer: layers[0],
                from: start,
                to: start.saturating_add(length - 1),
            });
            self.frame_range_more = layers[1..].to_vec();
            self.set_frame(self.frame);
            self.validate_selection();
        }
    }
}
