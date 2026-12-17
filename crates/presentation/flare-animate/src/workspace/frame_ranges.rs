//! Cut, Select All and Reverse Frames, and the menu on a right click of a frame.

use flare_editor::frames;

use super::*;
use flare_menubar::MenuAction;

impl Workspace {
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

    /// The frames the range commands act on: the selected ones, or with none selected the current
    /// frame, of the active layer.
    pub(super) fn frames_in_play(&self) -> Option<(LayerId, u32, u32)> {
        match self.frame_range {
            Some(r) => Some((r.layer, r.from, r.to)),
            None => Some((self.active_layer_id()?, self.frame, self.frame)),
        }
    }

    /// Cut Frames: remembers the frames for Paste Frames and takes them out, so what came after
    /// moves left. One undo step.
    pub fn cut_frames(&mut self) {
        let (Some(scene), Some((id, from, to))) = (self.scene_id(), self.frames_in_play()) else {
            return;
        };
        let Some(layer) = self.layer(id) else { return };
        // A layer that holds only a sound has no frames to take out: the sound goes instead.
        let taken = frames::remove_frames(scene, layer, from, to)
            .or_else(|| frames::remove_sounds(self.document(), scene, layer, from, to));
        let cut = frames::copy_frames_heard(self.document(), layer, from, to).zip(taken);
        let Some((clip, commands)) = cut else {
            self.report(tr!(self, "msg-nothing-to-cut"));
            return;
        };
        self.run_batch(commands, "cut frames");
        if self.status.is_none() {
            self.frame_clipboard = Some(clip);
            self.frame_focus.frames_copied_last = true;
            self.frame_range = None;
            self.set_frame(from);
            self.validate_selection();
        }
    }

    /// Select All Frames: every frame of the active layer, from the first to the end of its last
    /// keyframe. (The selection holds one layer's frames.)
    pub fn select_all_frames(&mut self) {
        let Some(layer) = self.active_layer() else {
            return;
        };
        let id = layer.id();
        let last = layer
            .spans()
            .last()
            .and_then(|s| u32::try_from(s.end() - 1).ok());
        match last {
            Some(last) => self.select_frames(id, 0, last),
            None => self.report(tr!(self, "msg-no-frames-to-select")),
        }
    }

    /// Reverse Frames: the keyframes of the selected frames in the opposite order, as one undo
    /// step. It needs frames selected, and whole keyframes.
    pub fn reverse_frames(&mut self) {
        let Some(range) = self.frame_range else {
            self.report(tr!(self, "msg-select-frames-to-reverse"));
            return;
        };
        let Some(scene) = self.scene_id() else { return };
        let Some(layer) = self.layer(range.layer) else {
            return;
        };
        match frames::reverse_frames(scene, layer, range.from, range.to) {
            Ok(commands) => {
                self.run_batch(commands, "reverse frames");
                self.set_frame(self.frame);
                self.validate_selection();
            }
            Err(refusal) => {
                let text = tr!(
                    self,
                    "msg-cannot-reverse",
                    &[("reason", &refusal.to_string())]
                );
                self.report(text);
            }
        }
    }

    /// Remove Frames (Shift+F5) and Clear Keyframe (Shift+F6) on the selected frames: every
    /// selected frame goes, or every keyframe that starts in them is cleared, on each selected
    /// layer, as one undo step.
    pub(super) fn frame_range_edit(&mut self, op: FrameOp, from: u32, to: u32) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let commands: Vec<_> = self
            .selected_frame_layers()
            .iter()
            .filter_map(|id| self.layer(*id))
            .filter_map(|layer| match op {
                FrameOp::ClearKeyframe => frames::clear_keyframes(scene, layer, from, to),
                _ => frames::remove_frames(scene, layer, from, to),
            })
            .flatten()
            .collect();
        if commands.is_empty() {
            return self.report_frame_op_refused(op);
        }
        self.run_batch(commands, op.label());
        self.frame_range = None;
        self.frame_range_more.clear();
        self.set_frame(from.min(self.frame));
        self.validate_selection();
    }

    /// The menu on a right click of a frame: where the frame operations are, in the order of
    /// Animate's own.
    pub(super) fn frame_menu(&mut self, ui: &mut egui::Ui) {
        let groups: [&[MenuAction]; 4] = [
            &[
                MenuAction::InsertFrame,
                MenuAction::InsertKeyframe,
                MenuAction::InsertBlankKeyframe,
                MenuAction::ClearKeyframe,
                MenuAction::RemoveFrame,
            ],
            &[MenuAction::ToggleMotionTween, MenuAction::ToggleShapeTween],
            &[
                MenuAction::CutFrames,
                MenuAction::CopyFrames,
                MenuAction::PasteFrames,
                MenuAction::SelectAllFrames,
                MenuAction::ReverseFrames,
            ],
            &[MenuAction::SplitSound],
        ];
        for (n, group) in groups.into_iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            for &action in group {
                // Here the three inserts say what they do; the menu bar has them under Insert.
                let label = match action {
                    MenuAction::InsertFrame => tr!(self, "msg-frame-insert"),
                    MenuAction::InsertKeyframe => tr!(self, "msg-frame-insert-keyframe"),
                    MenuAction::InsertBlankKeyframe => tr!(self, "msg-frame-insert-blank"),
                    _ => self.label(action),
                };
                let button = egui::Button::new(label);
                if ui.add_enabled(self.is_enabled(action), button).clicked() {
                    self.perform(action);
                    ui.close();
                }
            }
            if n == 0 {
                self.mark_menu(ui);
            }
        }
    }
}
